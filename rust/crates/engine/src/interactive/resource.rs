//! The chapter addresses a reference. A field addresses the text
//! that the reference places. The two can never share an offset.
use super::{Affinity, LineId, Row, Target, cells, stroke_bounds};
use crate::{
    BlockId, Document, Error, Fragment, Location, Offset, Point, Rect, ResourceField, ResourceTarget, Result, Snapshot,
    WritingMode,
    vdt::{LineRole, Object, Role},
};
use std::ops::Range;

/// Half-open range in one original field. Markup counts toward both
/// offsets. A generated prefix does not count toward either.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourceRange {
    /// Source belonging to the selected edition.
    pub target: ResourceTarget,
    /// First included scalar boundary.
    pub start: Offset,
    /// End boundary.
    pub end: Offset,
}
impl ResourceRange {
    /// Byte range suitable for Document::replace_resource.
    pub fn bytes(&self) -> Range<usize> {
        self.start.utf8..self.end.utf8
    }
    /// Web offsets in the original field.
    pub fn utf16(&self) -> Range<usize> {
        self.start.utf16..self.end.utf16
    }
    fn units(doc: &Document, target: &ResourceTarget, units: Range<usize>) -> Option<Self> {
        Some(Self {
            start: target.at_utf16(doc, units.start).ok()?,
            end: target.at_utf16(doc, units.end).ok()?,
            target: target.clone(),
        })
    }
}

/// A visible insertion point in a caption, note or table cell. The
/// owning Markdown block locates the placement, never the field text.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceCaret {
    /// Document revision that owns the geometry.
    pub revision: u64,
    /// Reference that placed this content.
    pub block: BlockId,
    /// Source of this text.
    pub target: ResourceTarget,
    /// Physical occurrence in this revision.
    pub line: LineId,
    /// Byte and UTF-16 boundary in the original field.
    pub offset: Offset,
    /// Which run supplies the caret geometry.
    pub affinity: Affinity,
    /// First endpoint in physical page coordinates.
    pub start: Point,
    /// Second endpoint in physical page coordinates.
    pub end: Point,
    /// Inline and block progression.
    pub writing: WritingMode,
    /// Visual direction at this edge.
    pub rtl: bool,
}
impl ResourceCaret {
    /// Midpoint of this stroke.
    pub fn center(&self) -> Point {
        Point::new((self.start.x + self.end.x) * 0.5, (self.start.y + self.end.y) * 0.5)
    }
    /// Physical bounds of this stroke with the given thickness.
    pub fn bounds(&self, thickness: f64) -> Rect {
        stroke_bounds(self.start, self.end, thickness)
    }
}

/// A contiguous visual region of a field selection. A logical range
/// may yield several regions in a bidi line or across a wrap.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceHighlight {
    /// Physical page containing the visible rectangle.
    pub page: usize,
    /// Canonical occurrence on the owning page.
    pub line: LineId,
    /// Interval including complete graphemes.
    pub source: ResourceRange,
    /// Physical page bounds.
    pub bounds: Rect,
    /// Whether logical order runs against physical order.
    pub rtl: bool,
}

fn field(f: &Fragment, role: LineRole) -> Option<ResourceField> {
    match role {
        LineRole::Caption => Some(ResourceField::Caption),
        LineRole::ResourceNote => Some(ResourceField::Note),
        LineRole::Cell(row, column) => {
            let Object::Table(table) = f.object.as_deref()? else { return None };
            Some(ResourceField::Cell { row, column: table.grid_cell(row, column)?.source_column? })
        }
        _ => None,
    }
}

fn placement(f: &Fragment, field: ResourceField) -> Option<Range<usize>> {
    if !matches!(f.role, Role::Table | Role::Figure) {
        return None;
    }
    match field {
        ResourceField::Cell { row, column } => {
            let Object::Table(table) = f.object.as_deref()? else { return None };
            if table.answer.is_some() {
                return None;
            }
            Some(table.source_cell(row, column)?.lines.clone())
        }
        ResourceField::Caption if f.caption.is_some() => Some(0..f.lines.len()),
        ResourceField::Note if f.resource_note.is_some() => Some(0..f.lines.len()),
        _ => None,
    }
}

impl Row<'_> {
    fn field_caret(self, view: &Snapshot, target: &ResourceTarget, edge: cells::Edge, offset: Offset) -> ResourceCaret {
        ResourceCaret {
            revision: view.revision(),
            block: self.f.block,
            line: self.id,
            target: target.clone(),
            offset,
            affinity: edge.side,
            start: self.project(edge.at, 0.),
            end: self.project(edge.at, self.line.line.height),
            writing: self.line.line.writing,
            rtl: edge.rtl,
        }
    }
}

impl Snapshot {
    /// Resolve a painted resource line to its field. Markdown paragraphs,
    /// assessment boxes, generated furniture and non-text cells have none.
    pub fn resource_target(&self, id: LineId) -> Option<ResourceTarget> {
        let row = Row::placed(self, id)?;
        let field = field(row.f, row.line.role)?;
        if self.figure_word(row.f, field).is_some() || !placement(row.f, field)?.contains(&id.line) {
            return None;
        }
        let target = ResourceTarget::new(row.f.anchor.clone()?, field);
        target.text(self.document())?;
        Some(target)
    }

    /// Smallest source interval covering the authored clusters on this
    /// line. Purely generated labels have no interval.
    pub fn resource_range(&self, id: LineId) -> Option<ResourceRange> {
        let target = self.resource_target(id)?;
        let units = self
            .line(id)?
            .line
            .glyphs
            .iter()
            .map(|g| g.source())
            .filter(|r| !r.is_empty())
            .reduce(|a, b| a.start.min(b.start)..a.end.max(b.end))?;
        ResourceRange::units(self.document(), &target, units)
    }

    /// Grapheme stops in physical order. One offset can have more than
    /// one position in mixed-direction text. A generated label alone
    /// returns an empty list. A line outside a text field returns None.
    pub fn resource_carets(&self, id: LineId) -> Option<Vec<ResourceCaret>> {
        let row = Row::placed(self, id)?;
        let target = self.resource_target(id)?;
        let text = target.text(self.document())?;
        let mut edges = row.edges();
        // Sweep the raw string once, even when visual order is reversed.
        // Merge touching edges before cloning the target or allocating
        // a full caret. Retain both edges at directional boundaries.
        edges.sort_unstable_by(|a, b| {
            a.unit
                .cmp(&b.unit)
                .then_with(|| a.at.total_cmp(&b.at))
                .then_with(|| (a.side != Affinity::Downstream).cmp(&(b.side != Affinity::Downstream)))
        });
        edges.dedup_by(|a, b| a.unit == b.unit && (a.at - b.at).abs() < 1e-8);
        let mut at = Offset::ZERO;
        let mut out = Vec::with_capacity(edges.len());
        for edge in edges {
            let utf8 = at.utf8 + crate::source::byte_of(&text[at.utf8..], edge.unit - at.utf16)?;
            at = Offset { utf8, utf16: edge.unit };
            out.push(row.field_caret(self, &target, edge, at));
        }
        let axis = row.project(1., 0.) - row.project(0., 0.);
        let along = |c: &ResourceCaret| c.start.x * axis.x + c.start.y * axis.y;
        out.sort_unstable_by(|a, b| along(a).total_cmp(&along(b)).then_with(|| a.offset.cmp(&b.offset)));
        Some(out)
    }

    /// Closest grapheme edge to a field byte in a particular occurrence.
    /// Affinity disambiguates visual edges at bidi boundaries and wraps.
    /// Returns None for an invalid byte or an unpainted source.
    pub fn resource_caret(
        &self,
        location: Location,
        field_name: ResourceField,
        byte: usize,
        side: Affinity,
    ) -> Option<ResourceCaret> {
        let f = self.fragment(location)?;
        if self.figure_word(f, field_name).is_some() {
            return None;
        }
        let target = ResourceTarget::new(f.anchor.clone()?, field_name);
        let unit = target.at_byte(self.document(), byte).ok()?.utf16;
        let mut best = None;
        let mut score = (usize::MAX, true);
        for line in placement(f, field_name)? {
            let row = Row::placed(self, LineId { location, line })?;
            if field(row.f, row.line.role) != Some(field_name) {
                continue;
            }
            for edge in row.edges() {
                let key = (edge.unit.abs_diff(unit), edge.side != side);
                if key < score {
                    best = Some((row, edge));
                    score = key;
                    if key == (0, false) {
                        break;
                    }
                }
            }
            if score == (0, false) {
                break;
            }
        }
        let (row, edge) = best?;
        let offset = target.at_utf16(self.document(), edge.unit).ok()?;
        Some(row.field_caret(self, &target, edge, offset))
    }

    /// Resolve a point on authored resource text. Padding, generated
    /// numbers, cell images and chapter text do not produce field carets.
    /// Use hit_test to select the object itself.
    pub fn resource_caret_at(&self, page: usize, point: Point) -> Option<ResourceCaret> {
        let hit = self.hit_test(page, point)?;
        let location = hit.location;
        let point = self.fragment_projection(location, page)?.inverse()?.apply(point);
        let f = self.fragment(location)?;
        let name = match hit.target {
            Target::Cell(row, column) => field(f, LineRole::Cell(row, column))?,
            Target::Auxiliary(role) => field(f, role)?,
            _ => return None,
        };
        if self.figure_word(f, name).is_some() {
            return None;
        }
        let target = ResourceTarget::new(f.anchor.clone()?, name);
        let local = f.transform.inverse()?.apply(point);
        for line in placement(f, name)?.rev() {
            let row = Row::placed(self, LineId { location, line })?;
            if field(row.f, row.line.role) != Some(name) || !row.line.advance_bounds().contains(local) {
                continue;
            }
            let axis = row.axis(point)?;
            let clusters = cells::cells(&row.line.line);
            if !clusters.iter().any(|c| c.left - 1e-8 <= axis && axis <= c.right + 1e-8) {
                continue;
            }
            let edge = row.nearest_in(axis, clusters.iter().flat_map(cells::Cell::edges))?;
            let offset = target.at_utf16(self.document(), edge.unit).ok()?;
            return Some(row.field_caret(self, &target, edge, offset));
        }
        None
    }

    /// Highlight a raw byte range in one placement of a field. Selections
    /// may include hidden markup. Only authored clusters produce regions.
    pub fn resource_highlights(
        &self,
        location: Location,
        field_name: ResourceField,
        bytes: Range<usize>,
    ) -> Result<Vec<ResourceHighlight>> {
        let f = self.fragment(location).ok_or(Error::InvalidPosition)?;
        if self.figure_word(f, field_name).is_some() {
            return Err(Error::InvalidPosition);
        }
        let target = ResourceTarget::new(f.anchor.clone().ok_or(Error::InvalidPosition)?, field_name);
        let units = self.resource_units(&target, bytes)?;
        let mut out = vec![];
        self.highlight_field(location, &target, units, &mut out)?;
        Ok(out)
    }

    /// Highlight all occurrences in a page window without scanning the
    /// preceding book. A non-visual field such as alt text yields no ink.
    pub fn visible_resource_highlights(
        &self,
        target: &ResourceTarget,
        bytes: Range<usize>,
        pages: Range<usize>,
    ) -> Result<Vec<ResourceHighlight>> {
        let units = self.resource_units(target, bytes)?;
        let mut out = vec![];
        if !units.is_empty() {
            for page in self.window(pages) {
                for view in self.projected_fragments(page.index).ok_or(Error::InvalidPosition)? {
                    let f = view.fragment;
                    if f.anchor.as_ref() == Some(&target.id)
                        && self.figure_word(f, target.field).is_none()
                        && placement(f, target.field).is_some()
                    {
                        let start = out.len();
                        self.highlight_field(view.location, target, units.clone(), &mut out)?;
                        if page.facing_page().is_some() {
                            super::clip_regions(&mut out, start, page, view.offset, |h| (&mut h.page, &mut h.bounds));
                        }
                    }
                }
            }
        }
        Ok(out)
    }
    fn resource_units(&self, target: &ResourceTarget, bytes: Range<usize>) -> Result<Range<usize>> {
        if bytes.start > bytes.end {
            return Err(Error::InvalidPosition);
        }
        Ok(target.at_byte(self.document(), bytes.start)?.utf16..target.at_byte(self.document(), bytes.end)?.utf16)
    }
    fn highlight_field(
        &self,
        location: Location,
        target: &ResourceTarget,
        units: Range<usize>,
        out: &mut Vec<ResourceHighlight>,
    ) -> Result<()> {
        let f = self.fragment(location).ok_or(Error::InvalidPosition)?;
        for line in placement(f, target.field).ok_or(Error::InvalidPosition)? {
            let id = LineId { location, line };
            let row = Row::placed(self, id).ok_or(Error::InvalidPosition)?;
            if field(row.f, row.line.role) != Some(target.field) {
                continue;
            }
            row.selection(units.clone(), |cell| {
                if let Some(source) = ResourceRange::units(self.document(), target, cell.source.clone()) {
                    out.push(ResourceHighlight {
                        page: location.page,
                        line: id,
                        source,
                        bounds: row.cell_bounds(cell),
                        rtl: cell.rtl,
                    })
                }
            });
        }
        Ok(())
    }
}
