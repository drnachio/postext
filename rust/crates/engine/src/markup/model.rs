use super::FrontMatter;
use crate::sequence::Sequence;
use crate::{Diagnostic, Offset, SourceRange};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// Attributes as authored, in a stable order.
pub type Attributes = BTreeMap<String, String>;

/// Logical address in a particular revision. A structural splice can change
/// later ordinals. Check the revision returned by the owning session.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct BlockId {
    /// Zero-based chapter.
    pub chapter: usize,
    /// Logical block ordinal within the chapter.
    pub index: usize,
}

impl BlockId {
    /// A place outside this book, in the longer one that it continues.
    pub const ELSEWHERE: Self = Self { chapter: usize::MAX, index: 0 };
}

/// Role of a list marker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListKind {
    /// Bullet item.
    Bullet,
    /// Numbered item.
    Ordered,
    /// Task, with its checked state.
    Task(bool),
}

/// Logical block before text measurement.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BlockKind {
    /// Prose, a footnote definition or a stanza.
    Paragraph,
    /// Heading from one to six.
    Heading(u8),
    /// A block quotation.
    Quote,
    /// List level, marker and explicit starting number.
    ListItem(ListKind, u8, Option<u32>),
    /// Open a named scope. Its attributes apply until the matching end.
    Begin(Arc<str>),
    /// Close a named scope.
    End(Arc<str>),
    /// Page break, numbering, contents, index or another named instruction.
    Directive(Arc<str>),
    /// Reference to a resource, including an inline Markdown table or image.
    Resource(Arc<str>),
    /// Display equation, with its TeX source.
    Math(Arc<str>),
    /// Verbatim listing with optional language.
    Code(Arc<str>),
    /// Music notation with format name.
    Score(Arc<str>),
    /// Diagram source with format name.
    Diagram(Arc<str>),
}

impl BlockKind {
    /// Public content-block name used at the host boundary.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Heading(_) => "heading",
            Self::Quote => "blockquote",
            Self::ListItem(..) => "listItem",
            Self::Begin(_) => "containerStart",
            Self::End(_) => "containerEnd",
            Self::Directive(_) => "directive",
            Self::Resource(_) => "resourceBlock",
            Self::Math(_) => "mathDisplay",
            Self::Code(_) => "code",
            Self::Score(_) => "score",
            Self::Diagram(_) => "diagram",
        }
    }
}

/// A semantic run of text. Values are retained for reflowable publication
/// independently of the final glyphs or any chosen graphics backend.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Inline {
    /// Ordinary formatted text.
    Text,
    /// A verbatim code span.
    Code,
    /// Hyperlink destination.
    Link(Arc<str>),
    /// Anchor or resource id. The authored attributes select the label form.
    Reference(Arc<str>),
    /// Footnote id.
    Footnote(Arc<str>),
    /// TeX for an inline formula.
    Math(Arc<str>),
    /// Bracketed citation cluster.
    Citation(Arc<str>),
    /// Ruby reading and whether its annotation covers the whole group.
    Ruby(Arc<str>, bool),
    /// A styled object, with its original label or alternative text.
    Object(Arc<str>, Arc<str>),
    /// One display character for a series of literal tabs. Each one
    /// advances to another stop when the paragraph has a tab policy.
    Tabs(u32),
    /// A named mark such as a script, direction, emphasis or book title.
    Mark(Arc<str>),
}

/// Style of a semantic text run.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Marks {
    /// Strong emphasis.
    pub bold: bool,
    /// Emphasis.
    pub italic: bool,
    /// Underlined text.
    pub underline: bool,
    /// Struck text.
    pub strike: bool,
    /// A small-cap lead-in can overlap a hyperlink or emphasis.
    pub small_caps: bool,
    /// The innermost named character style, also around links and code.
    pub character: Option<Arc<str>>,
}

impl Marks {
    /// A note call is set upright whatever the text around it.
    pub(crate) fn upright(&self) -> Self {
        Self { bold: false, italic: false, ..self.clone() }
    }
}

/// A run covering a half-open range in the block's display text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// UTF-16 code units in the displayed text.
    pub range: Range<usize>,
    /// Text emphasis independent of semantic role.
    pub marks: Marks,
    /// Meaning of this run.
    pub role: Inline,
    /// Additional authored properties.
    pub attrs: Attributes,
    /// Authored range for a replacement object, relative to the block in UTF-16.
    pub replacement: Option<Range<usize>>,
}

impl Inline {
    pub(crate) fn calls_note(&self) -> bool {
        matches!(self, Self::Footnote(_) | Self::Citation(_))
    }
}
impl Span {
    /// The language named by a passage such as `:ltr[…]{lang=fr}`.
    pub(crate) fn passage_language(&self) -> Option<&str> {
        let tag = self.attrs.get("lang")?.trim();
        let named = matches!(&self.role, Inline::Mark(name) if !matches!(&**name, "ltr" | "rtl"));
        (!named && !tag.is_empty()).then_some(tag)
    }
    /// The printed address of a link. It is always read as an address.
    pub(crate) fn address(&self) -> bool {
        matches!(self.role, Inline::Link(_)) && self.replacement.as_ref().is_some_and(Range::is_empty)
    }

    /// Text divided apart from the runs it touches, such as the DOI of an
    /// entry, whose prefix is not part of the address.
    pub(crate) fn apart(&self) -> bool {
        self.address() || self.attrs.contains_key("run")
    }

    /// An end mark appended to the block without a source interval.
    pub(crate) fn proof_end(&self) -> bool {
        self.replacement.as_ref().is_some_and(Range::is_empty)
            && (matches!(&self.role, Inline::Mark(name) if name.as_ref() == "proof-end")
                || matches!(self.role, Inline::Math(_)))
    }

    /// Whether the text is raised, `sup`, or lowered, `sub`. The base of a
    /// reading keeps it apart from its role.
    pub(crate) fn script(&self) -> Option<&str> {
        match &self.role {
            Inline::Mark(name) if matches!(&**name, "sup" | "sub") => Some(name),
            Inline::Ruby(..) | Inline::Footnote(_) | Inline::Reference(_) => {
                self.attrs.get(crate::style::annotations::SCRIPT).map(String::as_str)
            }
            _ => None,
        }
    }

    /// Hyperlink on text, code, a label, a swatch or an annotated base. The returned
    /// value is authored data. A consumer must resolve internal targets
    /// and validate external destinations before activating them.
    pub fn hyperlink(&self) -> Option<&str> {
        match &self.role {
            Inline::Link(url) => Some(url),
            Inline::Ruby(..) | Inline::Code | Inline::Mark(_) => self.attrs.get("href").map(String::as_str),
            Inline::Object(kind, _) if matches!(kind.as_ref(), "chip" | "swatch" | "conum" | "icon") => {
                self.attrs.get("href").map(String::as_str)
            }
            _ => None,
        }
    }
}

/// A piecewise linear map. Only a jump away from the previous source
/// position needs a new record. Ordinary paragraphs need no records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Jump {
    pub display: u32,
    pub original: u32,
    // At a line boundary this punctuation owns a preceding backslash.
    // The per-character source map still points at the printed character.
    pub escaped: bool,
    // Both sides of this markup gap belong to one paired ruby.
    pub reading: bool,
}

/// Text and its relationship to the original source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// Displayed text before numbering or reference resolution.
    pub value: Arc<str>,
    /// Runs in logical order.
    pub spans: Arc<[Span]>,
    pub(super) units: usize,
    pub(super) first: usize,
    pub(super) jumps: Arc<[Jump]>,
    pub(super) expansions: Arc<[Range<usize>]>,
    /// UTF-16 length of a generated number that ends in an ideographic
    /// comma or middle dot. The mark belongs to the number: a numeral that
    /// opens the title does not close it up.
    pub(crate) label: usize,
    /// Where the paragraph says that its lines end.
    pub(crate) given: Option<Arc<super::given::Given>>,
    /// A line can have editable space beyond its last printed glyph.
    pub(crate) editing: bool,
}

impl Text {
    pub(crate) fn reading_across(&self, at: usize) -> bool {
        self.jumps.binary_search_by_key(&(at as u32), |j| j.display).is_ok_and(|i| self.jumps[i].reading)
    }
    /// UTF-16 length in the display text.
    pub fn units(&self) -> usize {
        self.units
    }
    /// Walk attributed logical substrings once, converting the internal
    /// UTF-16 boundaries into borrowed UTF-8 slices without building a map.
    pub fn runs(&self) -> impl Iterator<Item = (&Span, &str)> {
        let mut chars = self.value.chars();
        let mut byte = 0;
        self.spans.iter().map(move |span| {
            let first = byte;
            let mut used = 0;
            while used < span.range.len() {
                let Some(c) = chars.next() else { break };
                byte += c.len_utf8();
                used += c.len_utf16();
            }
            (span, &self.value[first..byte])
        })
    }

    /// UTF-16 offset in the raw block for a code unit of display text.
    /// The end of the last character maps immediately after that character.
    pub fn original(&self, unit: usize) -> Option<usize> {
        if unit > self.units {
            return None;
        }
        let i = self.jumps.partition_point(|j| j.display as usize <= unit);
        Some(if i == 0 {
            self.first + unit
        } else {
            let j = self.jumps[i - 1];
            j.original as usize + unit - j.display as usize
        })
    }

    /// Convert a nonempty display range to a block-local UTF-16 interval.
    /// Opening and closing delimiters are excluded, but a generated object
    /// covers the original expression from which it was produced.
    pub fn original_range(&self, units: Range<usize>) -> Option<Range<usize>> {
        if units.start > units.end || units.end > self.units {
            return None;
        }
        let start = self.original(units.start)?;
        if units.is_empty() {
            return Some(start..start);
        }
        let at = self.spans.partition_point(|span| span.range.end <= units.start);
        let last = self.spans.partition_point(|span| span.range.start < units.end);
        let start = self.spans.get(at).and_then(|s| s.replacement.as_ref()).map_or(start, |r| r.start);
        let end = last
            .checked_sub(1)
            .and_then(|i| self.spans.get(i))
            .and_then(|s| s.replacement.as_ref())
            .map_or(self.original(units.end - 1)? + 1, |r| r.end);
        let start = self.expansion(start).map_or(start, |r| r.start);
        let end = self.expansion(end.saturating_sub(1)).map_or(end, |r| r.end);
        Some(start..end.max(start))
    }

    /// Where a unit of the text comes from, and how many units from it on come
    /// one after another from the same words of the block.
    pub(crate) fn direct(&self, unit: usize) -> Option<(usize, usize)> {
        let span = self.spans.get(self.spans.partition_point(|span| span.range.end <= unit));
        if unit >= self.units || span.is_some_and(|s| s.replacement.is_some()) || self.expansion(unit).is_some() {
            return None;
        }
        let expansion = self.expansions.get(self.expansions.partition_point(|r| r.end <= unit));
        let jump = self.jumps.get(self.jumps.partition_point(|j| j.display as usize <= unit));
        let stops = [span.map(|s| s.range.end), expansion.map(|r| r.start), jump.map(|j| j.display as usize)];
        let end = stops.into_iter().flatten().fold(self.units, usize::min);
        Some((self.original(unit)?, end - unit))
    }

    /// The text that comes from an interval of the block. The inverse of
    /// [Self::original_range] for the words that replace an expression.
    pub(crate) fn written_at(&self, source: Range<usize>) -> Option<Range<usize>> {
        let first = |at: usize| {
            let (mut low, mut high) = (0, self.units);
            while low < high {
                let mid = low + (high - low) / 2;
                if self.original(mid).is_some_and(|n| n < at) { low = mid + 1 } else { high = mid }
            }
            low
        };
        let range = first(source.start)..first(source.end);
        (range.start < range.end).then_some(range)
    }

    fn expansion(&self, unit: usize) -> Option<&Range<usize>> {
        let i = self.expansions.partition_point(|r| r.end <= unit);
        self.expansions.get(i).filter(|r| r.contains(&unit))
    }

    /// Where the expression starts whose printed words `unit` divides.
    pub(crate) fn divided_at(&self, unit: usize) -> Option<usize> {
        if self.expansions.is_empty() || unit >= self.units {
            return None;
        }
        let whole = self.expansion(self.original(unit)?)?;
        whole.contains(&self.original(unit.checked_sub(1)?)?).then_some(whole.start)
    }

    pub(crate) fn escape_at(&self, unit: usize) -> Option<usize> {
        let i = self.jumps.binary_search_by_key(&u32::try_from(unit).ok()?, |j| j.display).ok()?;
        let jump = self.jumps[i];
        jump.escaped.then(|| jump.original as usize - 1)
    }

    pub(crate) fn plain(value: &str, first: usize) -> Self {
        let units = Offset::len_of(value).utf16;
        let spans = if units == 0 {
            vec![]
        } else {
            vec![Span {
                range: 0..units,
                marks: Marks::default(),
                role: Inline::Text,
                attrs: Attributes::new(),
                replacement: None,
            }]
        };
        Self {
            value: value.into(),
            spans: spans.into(),
            units,
            first,
            jumps: Arc::default(),
            expansions: Arc::default(),
            label: 0,
            given: None,
            editing: false,
        }
    }
}

/// Directional isolate in display-text coordinates. Nested isolates
/// remain distinct even if both use the same direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Isolate {
    /// Half-open UTF-16 range in the displayed inline text.
    pub range: Range<usize>,
    /// Right-to-left when true, left-to-right otherwise.
    pub rtl: bool,
}

/// An inline annotation anchored to the source before layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    /// Mark name such as index or anchor.
    pub name: Arc<str>,
    /// Visible wording.
    pub label: Arc<str>,
    /// Mark-specific properties.
    pub attrs: Attributes,
    /// Original UTF-16 interval relative to the owning block. A mark
    /// before the first visible character may start at a negative offset.
    pub range: Range<i64>,
    /// The character it belongs to, in the same units as the range: the
    /// first of its own wording, else the one before it on its line, else
    /// the one after it, which may be in another block.
    pub anchor: i64,
}

/// One logical block. Its source position is held by the chapter index
/// so edits can shift later blocks without rewriting their text or geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Editorial role.
    pub kind: BlockKind,
    /// Authored attributes and scope.
    pub attrs: Attributes,
    /// Semantic runs, including their source correspondence.
    pub text: Text,
    /// Length of the block's public source range in original coordinates.
    pub length: Offset,
    /// Content of a table, definition list, notation or other rich block.
    pub model: Option<Arc<Value>>,
    /// Source and effective wording of a catalog figure, if overridden.
    pub figure: Option<Arc<super::Figure>>,
    /// Index entries and independent anchors.
    pub annotations: Arc<[Annotation]>,
    /// Language of the block, including inherited scopes.
    pub language: Option<Arc<str>>,
    /// Explicit or inherited base direction.
    pub direction: Option<Arc<str>>,
    /// Footnote defined by this paragraph.
    pub footnote: Option<Arc<str>>,
    /// Whether this continues a paragraph after a display equation.
    pub continues: bool,
    /// Whether line boundaries are significant.
    pub verse: bool,
}

impl Block {
    /// The spans of its text and of the words it sets on a picture.
    pub(crate) fn own_spans(&self) -> impl Iterator<Item = &Span> {
        let labels = self.figure.iter().flat_map(|f| f.labels.iter());
        self.text.spans.iter().chain(labels.flat_map(|l| l.text.spans.iter()))
    }
    pub(crate) fn has_table_gaps(&self) -> bool {
        !self.text.value.is_empty() && self.is_markdown_table()
    }
    pub(crate) fn is_markdown_table(&self) -> bool {
        matches!(self.kind, BlockKind::Resource(_))
            && self.model.as_ref().is_some_and(|m| m["table"]["model"]["rows"].is_array())
    }

    pub(crate) fn new(kind: BlockKind, length: Offset) -> Self {
        Self {
            kind,
            length,
            attrs: Attributes::new(),
            text: Text::plain("", 0),
            model: None,
            figure: None,
            annotations: Arc::default(),
            language: None,
            direction: None,
            footnote: None,
            continues: false,
            verse: false,
        }
    }
}

/// A parsed chapter with logarithmic position lookup in both source units.
#[derive(Clone, Debug)]
pub struct ParsedChapter {
    /// Parsed preamble with its original length.
    pub front: FrontMatter,
    /// Parser diagnostics.
    pub diagnostics: Arc<[Diagnostic]>,
    pub(crate) number: usize,
    pub(crate) glossary_uses: bool,
    pub(crate) figures: super::figure::Index,
    /// The first figure that sets words on each picture.
    pub(crate) labels: super::label::Index,
    pub(crate) comics: crate::comics::Index,
    pub(crate) boundaries: super::boundary::Index,
    pub(crate) leading: Offset,
    pub(crate) blocks: Sequence<Arc<Block>>,
}

impl ParsedChapter {
    /// Borrow the typed page, spread or strip attached to a block.
    pub fn comic(&self, index: usize) -> Option<&crate::comics::Script> {
        self.comic_entry(index).map(|p| p.1)
    }
    pub(crate) fn comic_entry(&self, index: usize) -> Option<(usize, &crate::comics::Script)> {
        let entries = self.comics.as_deref()?;
        let i = entries.binary_search_by_key(&index, |e| e.0).ok()?;
        Some((i, &entries[i].1))
    }
    /// Block indices and comic scripts in source order. Enumerate this
    /// iterator for the zero-based comic fence number within the chapter.
    pub fn comics(&self) -> impl ExactSizeIterator<Item = (usize, &crate::comics::Script)> {
        self.comics.as_deref().unwrap_or_default().iter().map(|(i, fence)| (*i, fence))
    }

    /// Number of semantic blocks, including nonprinting instructions.
    pub fn len(&self) -> usize {
        self.blocks.len()
    }
    /// Whether this chapter has no blocks.
    pub fn is_empty(&self) -> bool {
        self.blocks.len() == 0
    }
    /// Logical order, independent of later visual reordering.
    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.blocks.iter().map(AsRef::as_ref)
    }
    /// Borrow one block.
    pub fn block(&self, index: usize) -> Option<&Block> {
        self.blocks.get(index).map(AsRef::as_ref)
    }
    /// Block start and end in the original chapter file.
    pub fn range(&self, index: usize) -> Option<SourceRange> {
        let block = self.block(index)?;
        let start = self.leading + self.blocks.prefix(index);
        Some(SourceRange { chapter: self.number, start, end: start + block.length })
    }
    /// Original chapter interval of an annotation, even when the mark
    /// occurs before the block it belongs to.
    pub fn annotation_units(&self, index: usize, number: usize) -> Option<Range<usize>> {
        let mark = self.block(index)?.annotations.get(number)?;
        let base = i64::try_from(self.range(index)?.start.utf16).ok()?;
        Some(
            usize::try_from(base.checked_add(mark.range.start)?).ok()?
                ..usize::try_from(base.checked_add(mark.range.end)?).ok()?,
        )
    }

    /// Locate the block containing an original byte offset. Whitespace between
    /// blocks has no owner. An insertion at a block end belongs to that block.
    pub fn block_at(&self, byte: usize) -> Option<usize> {
        let byte = byte.checked_sub(self.leading.utf8)?;
        let (i, start, b) = self.blocks.locate(|_, end| byte < end.utf8).or_else(|| {
            let i = self.len().checked_sub(1)?;
            Some((i, self.blocks.prefix(i), self.blocks.get(i)?))
        })?;
        (byte <= start.utf8 + b.length.utf8).then_some(i)
    }
}
