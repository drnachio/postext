//! UI-independent reading, hit testing, movement and highlights. Only
//! geometry in the immutable snapshot is consulted. No font measurement,
//! shaping or editor protocol is required for a query.
mod cells;
mod hit;
mod motion;
mod resource;
mod selection;

use crate::{
    BlockId, Fragment, Location, Offset, PlacedLine, Point, Position, Rect, Snapshot, SourceRange, WritingMode,
};
pub use hit::{Hit, Target};
pub use motion::{Motion, Navigation, WordStop};
pub use resource::{ResourceCaret, ResourceHighlight, ResourceRange};
pub use selection::{Highlight, HighlightRegion, Selection};

// Keep only the newly added rectangles visible on this half of a spread.
// Preserve the order and logical addresses without a scratch allocation.
fn clip_regions<T>(
    out: &mut Vec<T>,
    first: usize,
    page: &crate::Page,
    offset: Point,
    physical: impl Fn(&mut T) -> (&mut usize, &mut Rect),
) {
    let mut keep = first;
    for i in first..out.len() {
        let (index, bounds) = physical(&mut out[i]);
        if let Some(b) = bounds.translate(offset).intersection(page.bleed) {
            *bounds = b;
            *index = page.index;
            out.swap(i, keep);
            keep += 1;
        }
    }
    out.truncate(keep);
}

/// Which side of an insertion point owns the caret. At a line wrap or
/// a direction change, the two sides can have different physical locations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Affinity {
    /// Edge of the logically preceding character.
    Upstream,
    /// Edge of the logically following character.
    #[default]
    Downstream,
}

/// A text line in a particular revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LineId {
    /// Page and fragment.
    pub location: Location,
    /// Index in [Fragment::positioned_lines], including any marker,
    /// caption, callout title or label.
    pub line: usize,
}

/// Resolved insertion point on a composed line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    /// Identifier of the owning revision.
    pub revision: u64,
    /// Original block.
    pub block: BlockId,
    /// Address of the painted line.
    pub line: LineId,
    /// Original chapter offsets at a valid scalar boundary.
    pub offset: Offset,
    /// Side of the insertion position.
    pub affinity: Affinity,
    /// First endpoint of the caret stroke on the physical page.
    pub start: Point,
    /// Other endpoint on the physical page.
    pub end: Point,
    /// Inline and block progression.
    pub writing: WritingMode,
    /// Direction of the run touching this edge.
    pub rtl: bool,
}
impl Caret {
    /// Original chapter and UTF-8 byte position.
    pub fn position(&self) -> Position {
        Position::new(self.block.chapter, self.offset.utf8)
    }
    /// Center of the caret segment in page pixels.
    pub fn center(&self) -> Point {
        Point::new((self.start.x + self.end.x) * 0.5, (self.start.y + self.end.y) * 0.5)
    }
    /// Physical bounds of a stroke with this thickness, centered on the insertion point.
    pub fn bounds(&self, thickness: f64) -> Rect {
        stroke_bounds(self.start, self.end, thickness)
    }
}

fn stroke_bounds(start: Point, end: Point, thickness: f64) -> Rect {
    let w = if thickness.is_finite() { thickness.max(0.0) } else { 0.0 };
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let n = dx.hypot(dy);
    let x = if n > 0.0 { dy.abs() * w / n } else { w };
    let y = if n > 0.0 { dx.abs() * w / n } else { w };
    Rect::new(start.x.min(end.x) - x * 0.5, start.y.min(end.y) - y * 0.5, dx.abs() + x, dy.abs() + y)
}

#[derive(Clone, Copy)]
struct Row<'a> {
    id: LineId,
    f: &'a Fragment,
    line: &'a PlacedLine,
    owner: BlockId,
    base: usize,
}
impl<'a> Row<'a> {
    fn new(snapshot: &'a Snapshot, id: LineId) -> Option<Self> {
        let mut row = Self::placed(snapshot, id)?;
        if let Some(frame) = &row.f.callout {
            let origin = frame.origin(row.line.role)?;
            if !origin.direct || row.line.line.source.end > origin.source.len() {
                return None;
            }
            row.base = origin.source.start;
        } else if !row.line.role.is_text() {
            let (owner, word) = snapshot.figure_line(row.f, row.line.role)?;
            // Generated prefixes have no editable clusters. A projected
            // expression can be selected as a unit via figure_source.
            if !word.verbatim || !row.line.line.glyphs.iter().any(|g| !g.source().is_empty()) {
                return None;
            }
            row.owner = owner;
            row.base = word.source.start;
        }
        Some(row)
    }
    fn placed(snapshot: &'a Snapshot, id: LineId) -> Option<Self> {
        let f = snapshot.fragment(id.location)?;
        Some(Self { id, f, line: f.positioned_line(id.line)?, owner: f.block, base: 0 })
    }
    fn axis(self, p: Point) -> Option<f64> {
        let local = self.f.transform.inverse()?.apply(p) - self.line.origin();
        if self.line.line.is_on_path() {
            return self.line.line.path_projection(local, false).map(|p| p.0);
        }
        Some(if self.line.line.writing.vertical() { local.y } else { local.x })
    }
    fn stroke(self, edge: cells::Edge) -> (Point, Point) {
        let line = &self.line.line;
        let previous = (edge.side == Affinity::Upstream) != edge.rtl;
        if let Some(axes) = line.path_axes(edge.at, previous) {
            let project = |y| self.f.transform.apply(self.line.origin() + axes.apply(Point::new(edge.at, y)));
            return (project(0.), project(line.height));
        }
        (self.project(edge.at, 0.), self.project(edge.at, line.height))
    }
    fn project(self, along: f64, across: f64) -> Point {
        let delta =
            if self.line.line.writing.vertical() { Point::new(across, along) } else { Point::new(along, across) };
        self.f.transform.apply(self.line.origin() + delta)
    }
    fn caret(self, view: &Snapshot, edge: cells::Edge) -> Option<Caret> {
        let id = self.owner;
        let start = view.source(id)?.start.utf16 + self.base;
        let doc = &view.document().chapter(id.chapter)?.source;
        let offset = doc.at_utf16(start.checked_add(edge.unit)?).ok()?;
        let (start, end) = self.stroke(edge);
        Some(Caret {
            revision: view.revision(),
            block: id,
            line: self.id,
            offset,
            affinity: edge.side,
            start,
            end,
            writing: self.line.line.writing,
            rtl: edge.rtl,
        })
    }
    fn range(self, view: &Snapshot) -> Option<SourceRange> {
        view.line_source(self.f, self.line)
    }
}

impl Snapshot {
    /// Borrow the painted line corresponding to an interaction result.
    pub fn line(&self, id: LineId) -> Option<&PlacedLine> {
        self.fragment(id.location)?.positioned_line(id.line)
    }

    /// Convert a physical column and line to the original source.
    pub fn line_range(&self, id: LineId) -> Option<SourceRange> {
        let f = self.fragment(id.location)?;
        self.line_source(f, f.positioned_line(id.line)?)
    }
}
