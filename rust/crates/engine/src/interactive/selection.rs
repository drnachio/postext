use super::{
    LineId, Row,
    cells::{self, Cell},
};
use crate::{BlockId, Error, Location, Position, Rect, Result, Snapshot, SourceRange};
use std::ops::Range;

/// Directional range of source text. Pass multiple selections to describe
/// disjoint ranges. An empty selection has no highlight area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Fixed position.
    pub anchor: Position,
    /// Moving end.
    pub focus: Position,
}
impl Selection {
    /// A range extending in either direction, including across chapters.
    pub const fn new(anchor: Position, focus: Position) -> Self {
        Self { anchor, focus }
    }
    /// Ordered, half-open source coordinates.
    pub fn ordered(self) -> Range<Position> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }
}
impl From<SourceRange> for Selection {
    fn from(value: SourceRange) -> Self {
        Self::new(Position::new(value.chapter, value.start.utf8), Position::new(value.chapter, value.end.utf8))
    }
}

/// One visually continuous highlight. A mixed-direction line can yield
/// multiple regions for one logical selection.
#[derive(Clone, Debug, PartialEq)]
pub struct Highlight {
    /// Ordinal of the supplied selection or annotation.
    pub selection: usize,
    /// Logical block.
    pub block: BlockId,
    /// Page on which bounds should be painted.
    pub page: usize,
    /// Owning page and fragment, even for the other half of a spread.
    pub location: Location,
    /// Index in the fragment, or None for a nontext object.
    pub line: Option<usize>,
    /// Actual selected source interval, including complete graphemes.
    pub source: SourceRange,
    /// Axis-aligned extent in page coordinates.
    pub bounds: Rect,
    /// Whether logical order runs back along the physical line.
    pub rtl: bool,
}

/// One continuous area of selection paint on a single page. Its
/// pieces retain their separate source ranges and writing directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighlightRegion<'a> {
    /// Ordinal of the supplied selection or annotation.
    pub selection: usize,
    /// Physical page on which to draw this area.
    pub page: usize,
    /// Union of adjoining bands in page coordinates.
    pub bounds: Rect,
    /// Nonempty slice in the original visual order.
    pub pieces: &'a [Highlight],
}

impl Highlight {
    fn same_line(a: &Self, b: &Self) -> bool {
        a.selection == b.selection
            && a.page == b.page
            && a.location == b.location
            && a.block == b.block
            && a.line.is_some()
            && a.line == b.line
    }

    /// Group adjoining text bands for painting without allocating
    /// another list or querying the document again. Pass the results of
    /// [Snapshot::highlights] or [Snapshot::visible_highlights] in order.
    /// Direction changes may join. Different selections, lines, objects,
    /// pages, unequal bands and gaps stay separate.
    pub fn regions(items: &[Self]) -> impl DoubleEndedIterator<Item = HighlightRegion<'_>> {
        items
            .chunk_by(|a, b| {
                if !Self::same_line(a, b) {
                    return false;
                }
                let (a, b) = (a.bounds, b.bounds);
                let near = |x: f64, y: f64| (x - y).abs() <= 1e-8;
                (near(a.y, b.y) && near(a.height, b.height) && (near(a.right(), b.x) || near(b.right(), a.x)))
                    || (near(a.x, b.x) && near(a.width, b.width) && (near(a.bottom(), b.y) || near(b.bottom(), a.y)))
            })
            .map(|pieces| {
                let (first, rest) = pieces.split_first().expect("chunk_by yields nonempty chunks");
                HighlightRegion {
                    page: first.page,
                    selection: first.selection,
                    bounds: rest.iter().fold(first.bounds, |r, part| r.union(part.bounds)),
                    pieces,
                }
            })
    }
}

struct Span {
    start: Position,
    end: Position,
    number: usize,
}

impl Span {
    fn resolve(view: &Snapshot, selection: Selection, number: usize) -> Result<Self> {
        view.offset(selection.anchor)?;
        view.offset(selection.focus)?;
        let Range { start, end } = selection.ordered();
        Ok(Self { start, end, number })
    }
    fn overlaps(&self, r: SourceRange) -> bool {
        self.start != self.end
            && self.start < Position::new(r.chapter, r.end.utf8)
            && Position::new(r.chapter, r.start.utf8) < self.end
    }
    fn push(&self, view: &Snapshot, row: Row<'_>, item: &Cell, out: &mut Vec<Highlight>) {
        let range = row.base + item.source.start..row.base + item.source.end;
        let source = if row.owner == row.f.block && row.f.callout.is_none() {
            view.body_source_units(row.f, range)
        } else {
            view.source_units(row.owner, range)
        };
        let Some(source) = source else {
            return;
        };
        out.push(Highlight {
            selection: self.number,
            block: row.owner,
            page: row.id.location.page,
            location: row.id.location,
            line: Some(row.id.line),
            source,
            bounds: row.cell_bounds(item),
            rtl: item.rtl,
        })
    }
    fn fragment(
        &self,
        view: &Snapshot,
        loc: Location,
        source_id: Option<BlockId>,
        out: &mut Vec<Highlight>,
    ) -> Result<()> {
        let f = view.fragment(loc).ok_or(Error::InvalidPosition)?;
        let r = if f.object.is_some() { view.fragment_source(f) } else { view.source(f.block) }
            .ok_or(Error::InvalidPosition)?;
        if f.object.is_some() {
            // A selection wholly inside an authored legend addresses
            // the text in each placement. Selecting the entire fence
            // still selects the complete graphic.
            for field in [crate::ResourceField::Caption, crate::ResourceField::Note] {
                let Some((owner, word)) = view.figure_word(f, field) else { continue };
                let Some(range) = view.source_units(owner, word.source.clone()) else { continue };
                if self.start < Position::new(range.chapter, range.start.utf8)
                    || self.end > Position::new(range.chapter, range.end.utf8)
                {
                    continue;
                }
                if source_id.is_some_and(|id| id != owner) || !word.verbatim {
                    return Ok(());
                }
                let start = view.offset(self.start)?.utf16 - range.start.utf16;
                let end = view.offset(self.end)?.utf16 - range.start.utf16;
                for line in 0..f.lines.len() {
                    let Some(row) = Row::new(view, LineId { location: loc, line }) else { continue };
                    if row.base == word.source.start && row.owner == owner {
                        row.selection(start..end, |item| self.push(view, row, item, out));
                    }
                }
                return Ok(());
            }
        }
        let design = matches!(f.role, crate::vdt::Role::Heading(_))
            && view.page(loc.page).is_some_and(|p| p.heading_band(loc.fragment).is_some());
        if (!self.overlaps(r) && !design) || source_id.is_some_and(|id| id != f.block) {
            return Ok(());
        }
        if f.object.is_some() {
            out.push(Highlight {
                selection: self.number,
                block: f.block,
                page: loc.page,
                location: loc,
                line: None,
                source: r,
                bounds: f.transform.bounds(f.bounds),
                rtl: false,
            });
            return Ok(());
        }
        let start = if r.chapter == self.start.chapter {
            view.offset(self.start)?.utf16.saturating_sub(r.start.utf16)
        } else {
            0
        };
        let end = if r.chapter == self.end.chapter {
            view.offset(self.end)?.utf16.saturating_sub(r.start.utf16)
        } else {
            usize::MAX
        };
        for line in 0..f.line_count() {
            let Some(row) = Row::new(view, LineId { location: loc, line }) else { continue };
            let start = start.saturating_sub(row.base);
            let end = end.saturating_sub(row.base);
            let content = &row.line.line;
            if content.source.start >= end || content.source.end <= start {
                continue;
            }
            row.selection(start..end, |item| self.push(view, row, item, out))
        }
        Ok(())
    }
}

impl Snapshot {
    /// Resolve multiple logical ranges in source order. The lookup starts
    /// at the first affected block, regardless of earlier book length.
    pub fn highlights(&self, selections: &[Selection]) -> Result<Vec<Highlight>> {
        let mut out = vec![];
        for (number, &selection) in selections.iter().enumerate() {
            let span = Span::resolve(self, selection, number)?;
            if span.start == span.end {
                continue;
            }
            for chapter in span.start.chapter..=span.end.chapter {
                let c = self.chapter(chapter).ok_or(Error::InvalidPosition)?;
                let start =
                    if chapter == span.start.chapter { span.start.byte.saturating_sub(c.leading.utf8) } else { 0 };
                let first = c.blocks.locate(|_, end| start < end.utf8).map_or(c.len(), |(i, _, _)| i);
                for index in first..c.len() {
                    let id = BlockId { chapter, index };
                    let r = self.source(id).ok_or(Error::InvalidPosition)?;
                    if Position::new(chapter, r.start.utf8) >= span.end {
                        break;
                    }
                    for loc in self.text_locations(id) {
                        span.fragment(self, loc, Some(id), &mut out)?;
                    }
                }
            }
        }
        Ok(out)
    }

    /// Borrow the contiguous paint regions in exchange flow order.
    /// On a mirrored sheet the first region of a horizontal line is
    /// the rightmost one. Vertical lines retain their inline order.
    /// Coordinates stay in physical page pixels, and selections, lines
    /// and the individual source pieces within a region keep their order.
    ///
    /// Pass the result of [Self::highlights] or [Self::visible_highlights]
    /// on this snapshot. Use [Highlight::regions] for physical order.
    pub fn flow_regions<'a>(&'a self, items: &'a [Highlight]) -> impl Iterator<Item = HighlightRegion<'a>> + 'a {
        let mirror = self.styles().page.mirrored_flow;
        items.chunk_by(Highlight::same_line).flat_map(move |line| {
            let item = &line[0];
            let reverse = mirror
                && line.len() > 1
                && item
                    .line
                    .and_then(|i| self.fragment(item.location)?.positioned_line(i))
                    .is_some_and(|l| !l.line.writing.vertical());
            let mut bands = Highlight::regions(line);
            std::iter::from_fn(move || if reverse { bands.next_back() } else { bands.next() })
        })
    }

    /// Intersect annotations or selections with a visible page window.
    /// Visit only requested pages and the source of a facing view.
    /// Clip a crossing highlight to each visible half of its spread.
    pub fn visible_highlights(&self, selections: &[Selection], pages: Range<usize>) -> Result<Vec<Highlight>> {
        let mut out = vec![];
        for (number, &selection) in selections.iter().enumerate() {
            let span = Span::resolve(self, selection, number)?;
            if span.start == span.end {
                continue;
            }
            for page in self.window(pages.clone()) {
                if page.facing_page().is_none() {
                    for fragment in 0..page.fragments.len() {
                        span.fragment(self, Location { page: page.index, fragment }, None, &mut out)?;
                    }
                    continue;
                }
                for view in self.projected_fragments(page.index).ok_or(Error::InvalidPosition)? {
                    let start = out.len();
                    span.fragment(self, view.location, None, &mut out)?;
                    super::clip_regions(&mut out, start, page, view.offset, |h| (&mut h.page, &mut h.bounds));
                }
            }
        }
        Ok(out)
    }

    /// Obtain the original Markdown interval of an annotation attached to
    /// this block. Hidden syntax can have an interval without painted text.
    pub fn annotation_range(&self, id: BlockId, number: usize) -> Option<SourceRange> {
        let span = self.chapter(id.chapter)?.annotation_units(id.index, number)?;
        let src = &self.document().chapter(id.chapter)?.source;
        Some(SourceRange {
            chapter: id.chapter,
            start: src.at_utf16(span.start).ok()?,
            end: src.at_utf16(span.end).ok()?,
        })
    }

    /// Raw text of a selection, joining chapters with the given separator.
    pub fn selected_source(&self, selection: Selection, separator: &str) -> Result<String> {
        let span = Span::resolve(self, selection, 0)?;
        let mut output = String::new();
        for index in span.start.chapter..=span.end.chapter {
            let source = &self.document().chapter(index).ok_or(Error::InvalidPosition)?.source;
            let a = if index == span.start.chapter { span.start.byte } else { 0 };
            let b = if index == span.end.chapter { span.end.byte } else { source.len().utf8 };
            if index > span.start.chapter {
                output.push_str(separator)
            }
            output.push_str(&source.slice(a..b)?);
        }
        Ok(output)
    }
}

impl Row<'_> {
    pub(super) fn cell_bounds(self, item: &Cell) -> Rect {
        let p = self.line.origin();
        let height = self.line.line.height;
        let width = item.right - item.left;
        if let Some(axes) = self.line.line.path_axes(item.left + width / 2., false) {
            return axes
                .then(crate::Transform::translation(p))
                .then(self.f.transform)
                .bounds(Rect::new(item.left, 0., width, height));
        }
        let bounds = if self.line.line.writing.vertical() {
            Rect::new(p.x, p.y + item.left, height, width)
        } else {
            Rect::new(p.x + item.left, p.y, width, height)
        };
        // A grouped pronunciation belongs to the whole base. Dragging
        // over just its first character must not select the next one.
        let readings = self.line.line.readings();
        let start = readings.partition_point(|r| r.source.start < item.source.start);
        let mut bounds = bounds;
        for (i, r) in readings.iter().enumerate().skip(start) {
            if r.source.start >= item.source.end {
                break;
            }
            if r.source.end <= item.source.end
                && let Some(ink) = self.line.reading_bounds(i)
            {
                bounds = bounds.union(ink);
            }
        }
        self.f.transform.bounds(bounds)
    }
    pub(super) fn selection(self, Range { start, end }: Range<usize>, mut emit: impl FnMut(&Cell)) {
        if start >= end {
            return;
        }
        let mut selected: Option<Cell> = None;
        for cell in cells::cells(&self.line.line) {
            // A zero-width discretionary break can be selected in
            // the source, but does not paint a separate highlight.
            if cell.text.is_empty() && cell.left == cell.right {
                continue;
            }
            if cell.source.start >= end || cell.source.end <= start {
                if let Some(item) = selected.take() {
                    emit(&item)
                }
                continue;
            }
            if !self.line.line.is_on_path()
                && let Some(prev) = &mut selected
                && prev.rtl == cell.rtl
                && (prev.right - cell.left).abs() < 1e-6
            {
                prev.right = cell.right;
                prev.source.start = prev.source.start.min(cell.source.start);
                prev.source.end = prev.source.end.max(cell.source.end);
            } else if let Some(item) = selected.replace(cell) {
                emit(&item)
            }
        }
        if let Some(item) = selected {
            emit(&item)
        }
    }
}
