//! Native Visual Document Tree. All indexes are zero-based and belong to
//! a single immutable revision. Tree and page clones share their storage.
//! Text positions refer to the unmodified Markdown of the owning chapter
//! or the local resource field identified by [LineRole].
pub use crate::markup::AuthoredBoundary;
mod backdrop;
mod box_art;
mod box_paint;
pub(crate) use backdrop::{Backdrop, Laid, Place};
pub use box_art::CalloutArt;
pub(crate) use box_art::place as place_art;
pub use box_paint::BoxPaint;
pub(crate) use box_paint::Form;
mod comic;
#[cfg(feature = "publication")]
pub(crate) use comic::PanelDrawing;
pub use comic::{Comic, ComicReading, ComicText, StripLine, StripNumber, StripPlacement};
mod composed;
mod reflow;
pub(crate) use composed::{Layer, ModuleDirectory, ModuleWindow};
pub use reflow::{FitChange, FitStep, ReflowChange, ReflowEvent};
pub(crate) use reflow::{Shortfall, Shortfalls};
mod design_role;
pub use design_role::DesignRole;
mod findings;
pub use composed::{
    ComposedFrame, ComposedModule, ComposedPage, ContinuationMark, FramePanel, FrameSurface, FrameText,
    ProjectedFragment,
};
pub use findings::CalloutOverflow;
pub(crate) use findings::Findings;
mod heading;
pub use heading::{
    CutText, HeadingBand, HeadingContent, HeadingElement, HeadingLink, HeadingText, RunningLink, TextCut,
};
mod columns;
pub(crate) mod label;
pub use columns::{ColumnGroup, GroupColumn};
pub use label::{PictureLabel, PictureLabels, UndrawnLabel};
mod diagram;
pub(crate) mod die;
pub use die::{DieCut, DieHole, Paper, Relief, ReliefPlate};
mod model;
pub(crate) use model::ConnectorMark;
mod shared;
mod slices;
pub(crate) use slices::{Cut, Filling};
pub use slices::{ImageSlices, SliceClamp};
mod table_frame;
pub use table_frame::TableFrame;
mod video;
pub use diagram::{Diagram, DiagramNode};
pub use video::{PlayMark, PlayShape, Video, VideoInk, VideoPlayer, VideoQr};
pub(crate) mod passages;
mod plate;
pub use plate::{Plate, PlateArea};
mod reading;
pub(crate) mod reference;
pub use model::{
    BlankReason, BookRow, Callout, CalloutOrigin, CalloutTab, Cell, Column, ContentsDesign, ContentsEntry, Decoration,
    DecorationSource, Fragment, Generated, GeneratedKind, HeadingSection, Image, IndexEntry, IndexTerm, LineNumberMark,
    LineRole, Location, NoteArea, NoteCode, Object, Page, PageRole, Part, PartBand, PartContent, PartElement,
    PartLeader, PlacedLine, Role, RunningElement, RunningKind, RunningOwner, SectionContent, Spread, Table, TablePart,
    TableRules, TaskBox, TextContour, TextExclusion,
};
pub use postext_layout::vdt::compact;
pub use reading::ReadingItem;
pub use reference::{ReferenceKind, ReferenceTarget};

use crate::sequence::Sequence;
use crate::{Block, BlockId, Document, FontLibrary, Offset, ParsedChapter, Position, Result, SourceRange, Styles};
use std::ops::Range;
use std::sync::Arc;

/// Work performed in the operation that produced a snapshot. These are
/// counts, independent of the host clock and scheduling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    /// Complete chapter parses.
    pub parsed_chapters: usize,
    /// Blocks read or reparsed, including nonprinting instructions.
    pub parsed_blocks: usize,
    /// Paragraph compositions, including retries for balance.
    pub measured: usize,
    /// Measurements reused from an earlier pass or revision.
    pub reused_paragraphs: usize,
    /// Number of completed passes.
    pub passes: usize,
    /// New pages assembled, excluding previously retained pages.
    pub composed_pages: usize,
    /// Pages shared from the previous revision.
    pub reused_pages: usize,
    /// The reference and pagination passes reached a fixed point.
    pub converged: bool,
}

/// What the place of other blocks owes to the letters of this one. The
/// number and the height of its lines count in any case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Influence {
    /// Nothing more.
    #[default]
    Free,
    /// The balance of the columns could move it, or set it a line longer or
    /// shorter. Its measurement keeps each setting that was tried.
    Offered,
    /// Its lines were broken for the place where they stand.
    Pinned,
}

/// For one logical block. Preserve both directions of the source map
/// together with the inputs that can be reused on the next revision.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub locations: Arc<[Location]>,
    pub measured: Option<Arc<crate::layout::Measured>>,
    pub influence: Influence,
}

pub(crate) type FrameIndex = std::collections::BTreeMap<Arc<str>, (usize, usize)>;

/// Locations and structure of one chapter, with one entry per logical block.
#[derive(Clone, Debug)]
pub(crate) struct ChapterIndex {
    pub frames: Option<Arc<FrameIndex>>,
    // Ordered block indexes whose paint depends on the absolute source offset.
    pub seeded: Option<Arc<[usize]>>,
    pub parsed: Arc<ParsedChapter>,
    pub entries: Sequence<Arc<Entry>>,
    // Sparse correspondence with the expanded 1.x content stream.
    pub exchange: Option<Arc<crate::layout::Exchange>>,
}

/// A complete result. Clone to retain the geometry and resources of a
/// revision while a session continues editing. No serialization or external
/// process is needed for traversal, text lookup or rendering.
#[derive(Clone, Debug)]
pub struct VisualDocument {
    pub(crate) document: Document,
    pub(crate) exercises: Arc<crate::exercises::Exercises>,
    pub(crate) styles: Arc<Styles>,
    pub(crate) scopes: crate::layout::ScopeCache,
    pub(crate) fonts: FontLibrary,
    pub(crate) chapters: Sequence<Arc<ChapterIndex>>,
    pub(crate) pages: Sequence<Arc<Page>, usize>,
    // The original flow had neither reservations nor paragraph loosening.
    // Keep this fact even when a later local edit reports a single pass.
    pub(crate) unreserved: bool,
    // Earliest block in the final chapter that can be paginated from
    // retained measurements after an independently verified page break.
    pub(crate) tail: Option<Arc<crate::layout::Tail>>,
    pub(crate) restarts: Arc<[usize]>,
    // What each chapter asked of the balancing of the book.
    pub(crate) asks: Arc<[crate::layout::Asks]>,
    pub(crate) sheets: Arc<std::collections::BTreeMap<BlockId, crate::layout::SheetPlan>>,
    pub(crate) targets: Arc<reference::Targets>,
    // What an edit of one chapter reads from the others.
    pub(crate) book: Option<Arc<crate::layout::Book>>,
    #[cfg(feature = "csl")]
    pub(crate) citations: Option<Arc<crate::citations::csl::Edition>>,
    pub(crate) content_review: Arc<crate::config::ContentReview>,
    pub(crate) diagnostics: Findings,
    pub(crate) statistics: Statistics,
}
/// A stable view of one completed composition.
pub type Snapshot = VisualDocument;

impl VisualDocument {
    /// Design text findings in the selected edition, taking account of the
    /// first chapter's front matter. The corresponding warning messages are
    /// also available in the document diagnostics.
    pub fn content_in_config(&self) -> &[crate::config::ContentInConfig] {
        &self.content_review.findings
    }
    /// Every setting of the edition that is not used as written: the notices
    /// of the document, and those that need its styles resolved — side
    /// columns held to a share of the page, inherited box styles and the
    /// frames of page templates.
    pub fn setting_notices(&self) -> Vec<crate::config::SettingNotice> {
        let styles = self.styles();
        let settings = self.document().config();
        let mut out = self.document().setting_notices().to_vec();
        out.extend(styles.section_margin_notices(settings));
        out.extend(styles.side_column_issues().iter().chain(styles.callout_issues()).map(Into::into));
        let own =
            |c: &serde_json::Value| ["pageTemplates", "labelStyles", "frameLooks"].iter().any(|k| c.get(k).is_some());
        let resources = self.document().resources().iter().map(|r| r.metadata());
        let marked = resources.clone().any(|r| r["anchors"].as_array().is_some_and(|a| !a.is_empty()));
        if marked || own(settings) || own(&settings["htmlViewer"]["overrides"]) {
            let page = &styles.page;
            let resources: Vec<_> = resources.cloned().collect();
            let issues = styles.templates().validate_with(&resources, page.dpi, styles.body.text.size);
            // Unknown keys are among the notices of the document.
            out.extend(issues.iter().filter(|issue| issue.kind != "unknownConfigKey").map(Into::into));
        }
        for (key, asked, used) in styles.grid.iter().flat_map(|g| {
            [("charsPerLine", g.clamped_chars, g.chars_per_line), ("linesPerPage", g.clamped_lines, g.lines_per_page)]
        }) {
            let path = format!("cjk.grid.{key}");
            out.extend(
                asked.map(|n| {
                    crate::config::SettingNotice::new("cjkGridClamped", path, n.to_string(), used.to_string())
                }),
            );
        }
        out
    }
    /// Physical indices where an authored directive restarted numbering.
    /// A format change on its own does not restart the counter.
    pub fn page_number_restarts(&self) -> &[usize] {
        &self.restarts
    }
    /// Borrow the citation edition used by this composition if any
    /// citation, bibliography or reference data was present.
    #[cfg(feature = "csl")]
    pub fn citations(&self) -> Option<&crate::citations::csl::Edition> {
        self.citations.as_deref()
    }

    /// Source publication retained by this result.
    pub fn document(&self) -> &Document {
        &self.document
    }
    /// Revision number within the owning session.
    pub fn revision(&self) -> u64 {
        self.document.revision()
    }
    /// Exact resolved styles used for composition.
    pub fn styles(&self) -> &Styles {
        &self.styles
    }
    /// Font instances referenced by physical glyph runs.
    pub fn fonts(&self) -> &FontLibrary {
        &self.fonts
    }
    /// Work counts for this result.
    pub fn statistics(&self) -> Statistics {
        self.statistics
    }
    /// Number of physical pages, including inserted blanks.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
    /// Borrow a single page in logarithmic time.
    pub fn page(&self, index: usize) -> Option<&Page> {
        self.pages.get(index).map(AsRef::as_ref)
    }
    /// Retain one page independently from the rest of the tree.
    pub fn retain_page(&self, index: usize) -> Option<Arc<Page>> {
        self.pages.get(index).cloned()
    }
    /// All physical pages in publication order.
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.pages.iter().map(AsRef::as_ref)
    }
    /// Traverse a bounded page window without walking the earlier chapters.
    pub fn window(&self, pages: Range<usize>) -> impl Iterator<Item = &Page> {
        (pages.start..pages.end.min(self.pages.len())).filter_map(|i| self.page(i))
    }
    /// Number of unique facing-page groups.
    pub fn spread_count(&self) -> usize {
        let verso = self.styles.page.before % 2;
        if self.pages.len() == 0 { 0 } else { (self.pages.len() + verso) / 2 + 1 - verso }
    }
    /// A physical pair. Page zero stands alone on the opening side, unless
    /// the book goes on from a longer one and starts on a verso.
    pub fn spread(&self, index: usize) -> Option<Spread<'_>> {
        if index >= self.spread_count() {
            return None;
        }
        let verso = self.styles.page.before % 2;
        let mut left = (index * 2 + verso).checked_sub(1).and_then(|n| self.page(n));
        let mut right = self.page(index * 2 + verso);
        if self.styles.page.right_binding {
            std::mem::swap(&mut left, &mut right)
        }
        Some(Spread { left, right })
    }
    /// The chapter's structural and source index.
    pub fn chapter(&self, index: usize) -> Option<&ParsedChapter> {
        Some(&self.chapters.get(index)?.parsed)
    }
    /// Borrow a logical block, including its semantic annotations.
    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.chapter(id.chapter)?.block(id.index)
    }
    /// Resolve a named destination.
    pub fn anchor(&self, key: &str) -> Option<BlockId> {
        self.reference_target(key).map(|d| d.block)
    }
    /// All named destinations in deterministic lexical order.
    pub fn anchors(&self) -> impl Iterator<Item = (&str, BlockId)> {
        self.reference_targets().map(|(key, d)| (key, d.block))
    }
    /// Source extent of a logical block, in both coordinate systems.
    pub fn source(&self, id: BlockId) -> Option<SourceRange> {
        self.chapter(id.chapter)?.range(id.index)
    }
    /// Resolve a block-local UTF-16 interval to exact source coordinates.
    pub fn source_units(&self, id: BlockId, units: Range<usize>) -> Option<SourceRange> {
        self.source(id)?.units(&self.document, units)
    }
    /// Resolve a title or label attribute on a box to its complete source
    /// value. This excludes quotes, the enclosing declaration and suffixes
    /// on later pages. A numbered title may still name its original note.
    /// Use [Self::line_source] for direct line-level correspondence.
    pub fn callout_source(&self, fragment: &Fragment, role: LineRole) -> Option<SourceRange> {
        let origin = fragment.callout.as_ref()?.origin(role)?;
        self.source_units(fragment.block, origin.source.clone())
    }

    /// Locate the current part's title in the original chapter. This
    /// works from the divider, a parity blank or a later body page.
    pub fn part_title_source(&self, page: usize) -> Option<SourceRange> {
        let part = self.page(page)?.part.as_ref()?;
        self.source_units(part.block, part.title_range.clone())
    }
    /// Resolve a fragment's own span in the original document. Generated
    /// bibliography paragraphs map to insertion points, including when
    /// several entries share an authored block. An inserted paragraph
    /// picture has an empty range just after its entire anchor. The
    /// original paragraph or closing delimiter keeps its own range.
    /// A physical column container addresses the complete fenced group.
    pub fn fragment_source(&self, fragment: &Fragment) -> Option<SourceRange> {
        if let Some(group) = fragment.column_group() {
            return self.column_source(group);
        }
        if let Some(g) = &fragment.generated {
            if let GeneratedKind::Exercise(owner) = g.kind {
                return self.source_units(owner, 0..0);
            }
            self.source_units(fragment.block, g.source.clone())
        } else {
            placement_source(
                &self.document,
                self.chapter(fragment.block.chapter)?,
                fragment.block.index,
                &fragment.role,
                fragment.anchor.as_deref(),
            )
        }
    }
    /// Locate the Markdown field supplying a placed figure's caption,
    /// note or alternative. Inherited catalog fields have their own
    /// [ResourceTarget](super::ResourceTarget) instead. The owner may
    /// be an earlier fence.
    pub fn figure_source(&self, fragment: &Fragment, field: crate::ResourceField) -> Option<SourceRange> {
        let (owner, word) = self.figure_word(fragment, field)?;
        self.source_units(owner, word.source.clone())
    }
    pub(crate) fn figure_word(
        &self,
        fragment: &Fragment,
        field: crate::ResourceField,
    ) -> Option<(BlockId, &crate::markup::FigureWord)> {
        let words = self.chapter(fragment.block.chapter)?.figure_words(fragment.anchor.as_deref()?)?;
        Some((words.owner, words.word(field)?))
    }
    pub(crate) fn figure_line(
        &self,
        fragment: &Fragment,
        role: LineRole,
    ) -> Option<(BlockId, &crate::markup::FigureWord)> {
        let field = match role {
            LineRole::Caption => crate::ResourceField::Caption,
            LineRole::ResourceNote => crate::ResourceField::Note,
            _ => return None,
        };
        self.figure_word(fragment, field)
    }
    pub(crate) fn text_locations(&self, id: BlockId) -> impl Iterator<Item = Location> + '_ {
        let figure = self.chapter(id.chapter).and_then(|c| c.figure_repeats(id));
        let repeats = figure.map_or(&[][..], |(_, r)| r);
        // A later figure fence can supply the words of a picture
        // inserted after a citing paragraph. That occurrence has no
        // authored resource block in the parser's list of repeats.
        let inserted = figure.and_then(|(key, _)| {
            let site = self.reference_target(key)?.block;
            (site.chapter == id.chapter
                && site != id
                && !matches!(&self.block(site)?.kind,crate::BlockKind::Resource(k) if k.as_ref()==key))
            .then_some((key, site))
        });
        let extra = inserted.into_iter().flat_map(move |(key, site)| {
            self.locations(site).iter().copied().filter(move |&loc| {
                self.fragment(loc).is_some_and(|f| f.object.is_some() && f.anchor.as_deref() == Some(key))
            })
        });
        let cut = repeats.partition_point(|other| other.index < id.index);
        repeats[..cut]
            .iter()
            .copied()
            .chain(std::iter::once(id))
            .chain(repeats[cut..].iter().copied())
            .flat_map(|other| self.locations(other))
            .copied()
            .chain(extra)
    }
    /// String carried in a 1.x exchange line. A plain greedy wrap can
    /// consume one collapsed separator. It has no glyph or caret stop
    /// and is outside [Self::line_source]. [PlacedLine::text] borrows
    /// the native text, including soft hyphens in code. The exchange
    /// spelling follows [Line::exchange_code_text](super::Line::exchange_code_text).
    pub fn exchange_line_text<'a>(&self, fragment: &Fragment, placed: &'a PlacedLine) -> std::borrow::Cow<'a, str> {
        let line = &placed.line;
        let mut out = std::borrow::Cow::Borrowed(line.text.as_ref());
        if placed.role == LineRole::CalloutTitle && fragment.callout.as_ref().is_some_and(|c| c.wrapped_space(placed)) {
            out.to_mut().push(' ');
        }
        if placed.role == LineRole::Body
            && fragment.generated.is_none()
            && let Some(measured) = self.entry(fragment.block).and_then(|e| e.measured.as_ref())
            && (measured.plain_greedy && !line.formatted_fallback || line.plain_fallback)
            && !line.resumed_wrap
        {
            if line.text.contains('\t') {
                out = std::borrow::Cow::Owned(line.text.replace('\t', " "));
            }
            if !line.last
                && !line.hyphenated
                && line.plain.end < measured.text.units()
                && let Some(end) = self.line_source(fragment, placed).map(|s| s.end.utf8)
                && let Some(chapter) = self.document.chapter(fragment.block.chapter)
            {
                let separator = |at: usize| {
                    chapter
                        .source
                        .slice(at..at.saturating_add(1))
                        .is_ok_and(|s| matches!(s.as_ref(), " " | "\t" | "\n"))
                };
                if separator(end)
                    || (matches!(fragment.role, Role::Heading(_))
                        && chapter.source.slice(end..end.saturating_add(2)).is_ok_and(|s| s == "\\\\"))
                    || (chapter.source.slice(end..end.saturating_add(3)).is_ok_and(|s| s == "\u{200b}")
                        && separator(end + 3))
                {
                    if let std::borrow::Cow::Borrowed(text) = out {
                        let mut copy = String::with_capacity(text.len() + 1);
                        copy.push_str(text);
                        out = std::borrow::Cow::Owned(copy);
                    }
                    out.to_mut().push(' ');
                }
            }
        }
        if let Some((title, style)) = fragment.title.as_deref().zip(fragment.written.as_deref())
            && !line.last
            && !line.hyphenated
            && crate::paragraph::plain_greedy(title, style)
        {
            out.to_mut().push(' ');
        }
        if !line.code_boxes().is_empty() && out.contains('\u{ad}') {
            out.to_mut().retain(|c| c != '\u{ad}');
        }
        out
    }

    /// Exact Markdown span of the indexed field in [Line::tabs](super::Line::tabs).
    /// Returns no span for generated text, local fields without a verbatim
    /// source mapping, or an out-of-range index.
    pub fn tab_source(&self, fragment: &Fragment, line: &PlacedLine, index: usize) -> Option<SourceRange> {
        self.inline_source(fragment, line, line.line.tabs().get(index)?.source())
    }

    /// The authored base of an attached reading, in both UTF-8 bytes
    /// and UTF-16 code units within the original chapter. Reading text
    /// itself does not add positions to an editable paragraph.
    pub fn reading_source(&self, fragment: &Fragment, line: &PlacedLine, index: usize) -> Option<SourceRange> {
        self.inline_source(fragment, line, line.line.readings().get(index)?.source.clone())
    }

    fn inline_source(
        &self,
        fragment: &Fragment,
        line: &PlacedLine,
        local: std::ops::Range<usize>,
    ) -> Option<SourceRange> {
        if local.is_empty() || fragment.generated.is_some() {
            return None;
        }
        match line.role {
            LineRole::Body => self.body_source_units(fragment, local),
            role @ (LineRole::CalloutTitle | LineRole::CalloutLabel) => {
                let origin = fragment.callout.as_ref()?.origin(role)?;
                if !origin.direct || local.end > origin.source.len() {
                    return None;
                }
                let base = origin.source.start;
                self.source_units(fragment.block, base + local.start..base + local.end)
            }
            role @ (LineRole::Caption | LineRole::ResourceNote) => {
                let (id, word) = self.figure_line(fragment, role)?;
                if !word.verbatim || local.end > word.source.len() {
                    return None;
                }
                self.source_units(id, word.source.start + local.start..word.source.start + local.end)
            }
            _ => None,
        }
    }
    /// Where the citation that this line leaves unfinished begins.
    fn divided_citation(&self, fragment: &Fragment, placed: &PlacedLine) -> Option<usize> {
        let authored = &self.block(fragment.block)?.text;
        let cited = |s: &&crate::markup::Span| matches!(s.role, crate::Inline::Citation(_));
        if placed.line.last || !authored.spans.iter().any(|s| cited(&s)) {
            return None;
        }
        let text = self.line_text(fragment, placed.role)?;
        let end = placed.line.plain.end;
        let before = text.original_range(end.checked_sub(1)?..end)?;
        let after = text.original_range(end..end + 1)?;
        let found = authored.spans.iter().filter(cited).any(|s| s.replacement.as_ref() == Some(&before));
        (found && before == after).then_some(before.start)
    }

    /// Source interval paired with [Self::exchange_line_text] in the
    /// 1.x format. A trailing unprinted soft hyphen ends that interval
    /// before the control, even if a closing backtick follows it.
    /// A citation that continues on the next line belongs to that line, and
    /// so do the words that stand for a term of the glossary.
    /// Use [Self::line_source] for native editing, including the control.
    pub fn exchange_line_source(&self, fragment: &Fragment, placed: &PlacedLine) -> Option<SourceRange> {
        let line = &placed.line;
        let divided = || self.line_text(fragment, placed.role)?.divided_at(line.plain.end);
        if let Some(end) = self.divided_citation(fragment, placed).or_else(divided)
            && end >= line.source.start
            && end < line.source.end
            && let Some(source) = self.inline_source(fragment, placed, line.source.start..end)
        {
            return Some(source);
        }
        if !line.code_boxes().is_empty() && line.text.ends_with('\u{ad}') {
            let removed = line.text.chars().rev().take_while(|&ch| ch == '\u{ad}').count();
            if let Some(at) = line.plain.end.checked_sub(removed)
                && let Some(text) = self.line_text(fragment, placed.role)
                && let Some(end) = text.original(at)
                && end >= line.source.start
                && end < line.source.end
                && let Some(source) = self.inline_source(fragment, placed, line.source.start..end)
            {
                return Some(source);
            }
        }
        self.line_source(fragment, placed)
    }

    /// Resolve the source of the given placed text line.
    pub fn line_source(&self, fragment: &Fragment, line: &PlacedLine) -> Option<SourceRange> {
        if fragment.is_listed() && line.role == LineRole::Generated {
            return self.source_units(fragment.block, line.line.source.clone());
        }
        if fragment.generated.is_some() {
            return self.fragment_source(fragment);
        }
        match line.role {
            LineRole::CalloutTitle | LineRole::CalloutLabel => {
                self.inline_source(fragment, line, line.line.source.clone())
            }
            LineRole::Body | LineRole::Initial | LineRole::Hanging => {
                self.body_source_units(fragment, line.line.source.clone())
            }
            role @ (LineRole::Caption | LineRole::ResourceNote) => {
                let Some((id, word)) = self.figure_line(fragment, role) else { return self.source(fragment.block) };
                let start = word.source.start;
                let local = &line.line.source;
                if local.end > word.source.len() || !word.verbatim {
                    self.source_units(id, word.source.clone())
                } else {
                    self.source_units(id, start + local.start..start + local.end)
                }
            }
            _ => self.source(fragment.block),
        }
    }
    /// Address a block from an original UTF-8 byte position.
    pub fn block_at(&self, at: Position) -> Option<BlockId> {
        let offset = self.document.offset(at).ok()?;
        self.chapter(at.chapter)?
            .block_at(at.byte)
            .map(|index| BlockId { chapter: at.chapter, index })
            .or_else(|| self.heading_at(at, offset.utf16))
    }
    /// All physical placements of a block, including continuations.
    pub fn locations(&self, id: BlockId) -> &[Location] {
        self.entry(id).map_or(&[], |e| e.locations.as_ref())
    }
    pub(crate) fn entry(&self, id: BlockId) -> Option<&Entry> {
        self.chapters.get(id.chapter)?.entries.get(id.index).map(AsRef::as_ref)
    }
    /// Boundary before a source block, independently of physical flow.
    /// Returned IDs and source offsets belong to this immutable revision.
    pub fn boundary_before(&self, id: BlockId) -> Option<&AuthoredBoundary> {
        self.chapter(id.chapter)?.boundary_before(id.index)
    }

    /// Authored boundary on the first fragment only. A callout's first
    /// child keeps the source ownership even if a reading format applies
    /// the presentation rule to the entire group.
    pub fn fragment_boundary(&self, loc: Location) -> Option<&AuthoredBoundary> {
        let f = self.fragment(loc)?;
        let boundary = self.boundary_before(f.block)?;
        // A cited picture or a generated list can share the logical
        // address and even occur before the prose on the sheet.
        let block = self.block(f.block)?;
        let primary = |g: &Fragment| {
            g.first_line == 0
                && g.generated.is_none()
                && !matches!(g.role, Role::Note(_))
                && !(g.callout.is_some() && matches!(block.kind, crate::BlockKind::Code(_)))
                && (g.object.is_none()
                    || !matches!(
                        block.kind,
                        crate::BlockKind::Paragraph
                            | crate::BlockKind::Heading(_)
                            | crate::BlockKind::Quote
                            | crate::BlockKind::ListItem(..)
                    ))
        };
        if !primary(f) {
            return None;
        }
        self.locations(f.block)
            .iter()
            .copied()
            .find(|&at| self.fragment(at).is_some_and(primary))
            .filter(|&at| at == loc)
            .map(|_| boundary)
    }

    /// Borrow a placed fragment.
    pub fn fragment(&self, loc: Location) -> Option<&Fragment> {
        self.page(loc.page)?.fragments.get(loc.fragment)
    }
    /// Convert a byte position to the two offsets supported by the editor.
    pub fn offset(&self, position: Position) -> Result<Offset> {
        self.document.offset(position)
    }
}

impl Fragment {
    /// Resource a placed object shows.
    pub(crate) fn resource_key(&self) -> Option<&Arc<str>> {
        self.object.as_ref().and(self.anchor.as_ref())
    }

    /// Whether it is a row of a list the document makes of itself.
    pub(crate) fn is_listed(&self) -> bool {
        self.list() != 0
    }

    /// The kind of list it is a row of, or zero. Rows of two lists can
    /// have one block and one ordinal.
    pub(crate) fn list(&self) -> u8 {
        self.generated.as_ref().map_or(0, |g| match g.kind {
            GeneratedKind::Contents(_) => 1,
            GeneratedKind::Index(_) => 2,
            GeneratedKind::Glossary(_) => 3,
            GeneratedKind::Definition(_) => 4,
            _ => 0,
        })
    }

    /// Entry sharing this directive, including continuations on later pages.
    pub fn contents_entry(&self) -> Option<&ContentsEntry> {
        match &self.generated.as_ref()?.kind {
            GeneratedKind::Contents(entry) => Some(entry),
            _ => None,
        }
    }
}

/// Diagnostics and the public VDT must resolve insertions against
/// the same revision. Never retain absolute source offsets in a page.
pub(crate) fn placement_source(
    doc: &Document,
    chapter: &ParsedChapter,
    index: usize,
    role: &Role,
    anchor: Option<&str>,
) -> Option<SourceRange> {
    let mut range = chapter.range(index)?;
    if matches!(role, Role::Figure | Role::Table)
        && let Some(key) = anchor
        && doc.resource(key).is_some_and(|r| r.placement(doc, "position") == "paragraph")
        && !matches!(&chapter.block(index)?.kind,crate::BlockKind::Resource(k) if k.as_ref()==key)
    {
        range.start = range.end;
    }
    Some(range)
}

impl Snapshot {
    /// First painted fragment of the contents destination. A part without
    /// its own page points to the first block after the divider. Missing
    /// destinations stay absent, including during an unconverged pass.
    pub fn contents_destination(&self, fragment: &Fragment) -> Option<Location> {
        let entry = fragment.contents_entry()?;
        let places = self.locations(entry.destination?);
        let Some(key) = &entry.resource else { return places.first().copied() };
        places.iter().copied().find(|&at| self.fragment(at).and_then(Fragment::resource_key) == Some(key))
    }
}
