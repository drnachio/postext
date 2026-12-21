use super::{Affinity, Caret, LineId, Row};
use crate::{
    BlockId, Location, Point, Position, Rect, Snapshot, SourceRange,
    vdt::{LineRole, Object},
};

/// The editorial element under the pointer. Generated content retains
/// the address of its owner even when it has no editable character.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Target {
    /// Editable text.
    Text(Caret),
    /// An image or vector object.
    Image,
    /// Table cell at zero-based logical coordinates.
    Cell(usize, usize),
    /// A marker, generated caption, annotation or navigation line.
    Auxiliary(LineRole),
    /// A block with no more specific target at the point.
    Fragment,
}

/// Exact object hit, with no snapping through whitespace.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Address on the owning page. A facing view keeps this address.
    pub location: Location,
    /// Source owner.
    pub block: BlockId,
    /// Element at the point.
    pub target: Target,
    /// Physical bounds on the page supplied to the hit test.
    pub bounds: Rect,
    /// Original source range of the element.
    pub source: SourceRange,
}

fn finite(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

impl Snapshot {
    /// Find a character edge by its position in original Markdown. Inside
    /// markup the nearest real character edge is used. At a wrap or bidi
    /// boundary affinity selects the preceding or following visual run.
    pub fn caret(&self, position: Position, side: Affinity) -> Option<Caret> {
        let id = self.block_at(position)?;
        let unit = self.offset(position).ok()?.utf16 - self.source(id)?.start.utf16;
        let mut best = None;
        let mut score = (usize::MAX, true);
        for location in self.text_locations(id) {
            let fragment = self.fragment(location)?;
            for (line, placed) in fragment.lines.iter().enumerate() {
                let Some(row) = Row::new(self, LineId { location, line }) else { continue };
                if row.owner != id {
                    continue;
                }
                if !placed.role.is_text()
                    && !self
                        .figure_line(fragment, placed.role)
                        .is_some_and(|(_, w)| (w.source.start..=w.source.end).contains(&unit))
                {
                    continue;
                }
                let range = &placed.line.source;
                let bound =
                    (row.base + range.start).saturating_sub(unit).max(unit.saturating_sub(row.base + range.end));
                if bound > score.0 {
                    continue;
                }
                for edge in row.edges() {
                    let key = ((row.base + edge.unit).abs_diff(unit), edge.side != side);
                    if key < score {
                        score = key;
                        best = Some((row, edge));
                        if key == (0, false) {
                            return row.caret(self, edge);
                        }
                    }
                }
            }
        }
        let (row, edge) = best?;
        let mut result = row.caret(self, edge)?;
        // A heading or list marker shares its first painted edge. Retain
        // the requested source position so a move at file start is stable.
        if row.base == 0 && unit < edge.unit && row.extreme(false).is_some_and(|s| s.unit == edge.unit) {
            result.offset = self.offset(position).ok()?;
        }
        Some(result)
    }

    /// Closest editable edge inside a text block on this page. Page
    /// margins and the gap between columns do not select a block.
    /// The stroke stays on the owning line's page. Use projected_bounds
    /// to show it on the facing page or to split it over the spine.
    pub fn caret_at(&self, page: usize, point: Point) -> Option<Caret> {
        self.find_caret(page, point, true)
    }
    /// Resolve a click to a Markdown source position, including the
    /// start of an inline resource reference. This matches the chapter
    /// lookup used by the 1.x editor. Floating objects have no in-flow
    /// insertion point. Use resource_caret_at to edit the painted field
    /// itself and caret_at for a physical stroke in chapter text.
    pub fn chapter_position_at(&self, page: usize, point: Point) -> Option<Position> {
        if let Some(caret) = self.caret_at(page, point) {
            return Some(caret.position());
        }
        let hit = self.hit_test(page, point)?;
        let f = self.fragment(hit.location)?;
        let point = self.fragment_projection(hit.location, page)?.inverse()?.apply(point);
        if f.floating || !f.bounds.contains(f.transform.inverse()?.apply(point)) {
            return None;
        }
        let res = self.document().resource(f.anchor.as_deref()?)?;
        matches!(res.placement(self.document(), "position").as_str(), Some("here" | "paragraph"))
            .then(|| Position::new(hit.block.chapter, hit.source.start.utf8))
    }
    /// Snap to the closest editable line, including in an empty margin.
    /// Empty and decorative pages return None.
    pub fn nearest_caret(&self, page: usize, point: Point) -> Option<Caret> {
        self.find_caret(page, point, false)
    }

    // Reading ink may lie entirely outside the advance box or over a
    // neighbouring character. Prefer a real reading hit to the neighbouring
    // line's whitespace and search only the edges of its own base.
    fn reading_hit(&self, f: &crate::Fragment, location: Location, point: Point, local: Point) -> Option<Hit> {
        for (line, placed) in f.lines.iter().enumerate().rev() {
            for (i, r) in placed.line.readings().iter().enumerate().rev() {
                let Some(bounds) = placed.reading_bounds(i) else { continue };
                if !bounds.contains(local)
                    || !r.runs.iter().any(|g| g.ink_bounds().is_some_and(|ink| ink.contains(local - placed.origin())))
                {
                    continue;
                }
                let row = Row::new(self, LineId { location, line })?;
                let edges = super::cells::cells(&placed.line)
                    .into_iter()
                    .filter(|cell| {
                        !cell.source.is_empty() && cell.source.start < r.source.end && r.source.start < cell.source.end
                    })
                    .flat_map(|cell| cell.edges());
                let edge = row.nearest_in(row.axis(point)?, edges)?;
                let caret = row.caret(self, edge)?;
                return Some(Hit {
                    location,
                    block: row.owner,
                    target: Target::Text(caret),
                    bounds: f.transform.bounds(bounds),
                    source: self.reading_source(f, placed, i)?,
                });
            }
        }
        None
    }

    fn find_caret(&self, page: usize, point: Point, inside: bool) -> Option<Caret> {
        if !finite(point) {
            return None;
        }
        let p = self.page(page)?;
        let clip = p.facing_page().map(|_| p.bleed);
        if inside && clip.is_some_and(|b| !b.contains(point)) {
            return None;
        }
        let mut best = None;
        let mut margin = None;
        let mut distance = f64::INFINITY;
        for projected in self.projected_fragments(page)?.rev() {
            let location = projected.location;
            let f = projected.fragment;
            let point = point - projected.offset;
            if f.lines.iter().any(|l| !l.line.readings().is_empty())
                && let Some(local) = f.transform.inverse().map(|m| m.apply(point))
                && let Some(Hit { target: Target::Text(caret), .. }) = self.reading_hit(f, location, point, local)
            {
                return Some(caret);
            }
            if inside {
                let Some(inverse) = f.transform.inverse() else { continue };
                let local = inverse.apply(point);
                // Raised letters and hung opening punctuation can sit
                // outside the column. Their advances remain editable.
                if !f.bounds.contains(local)
                    && !f.opening.as_deref().is_some_and(|o| {
                        o.initial.is_some()
                            && f.lines
                                .iter()
                                .take_while(|l| l.role != LineRole::Body)
                                .any(|l| l.role.is_text() && l.advance_bounds().contains(local))
                    })
                {
                    // A real neighbouring column takes precedence over a
                    // hanging gap or the final tracked edge outside the box.
                    if margin.is_none()
                        && let Some(line) = f.lines.iter().position(|l| {
                            l.role.is_text()
                                && (l.line.hanging_advance > 0.
                                    || (l.line.alignment > 0. && l.line.letter_spacing + l.line.tracking > 0.))
                                && l.advance_bounds().expand(1e-8).contains(local)
                        })
                    {
                        margin = Some((LineId { location, line }, point));
                    }
                    continue;
                }
            }
            for (line, l) in f.lines.iter().enumerate() {
                if !l.role.is_text()
                    && (Row::new(self, LineId { location, line }).is_none()
                        || (inside && !l.advance_bounds().contains(f.transform.inverse()?.apply(point))))
                {
                    continue;
                }
                let mut bounds = f.transform.bounds(l.advance_bounds());
                if let Some(clip) = clip {
                    let Some(visible) = bounds.translate(projected.offset).intersection(clip) else { continue };
                    bounds = visible.translate(Point::ZERO - projected.offset);
                }
                let d = bounds.distance_squared(point);
                if d < distance {
                    best = Some((LineId { location, line }, point));
                    distance = d
                }
            }
        }
        let (id, point) = best.or(margin)?;
        let row = Row::new(self, id)?;
        row.caret(self, row.nearest(row.axis(point)?)?)
    }

    /// Test the topmost object or line at a point in physical page pixels.
    /// Use nearest_caret for nearest-text behavior in a margin or gutter.
    pub fn hit_test(&self, page: usize, point: Point) -> Option<Hit> {
        let p = self.page(page)?;
        if !finite(point) || (p.facing_page().is_some() && !p.bleed.contains(point)) {
            return None;
        }
        for projected in self.projected_fragments(page)?.rev() {
            let location = projected.location;
            let f = projected.fragment;
            let point = point - projected.offset;
            let Some(inverse) = f.transform.inverse() else { continue };
            let local = inverse.apply(point);
            let block = f.block;
            let source = self.fragment_source(f)?;
            let hit = |target, bounds| Hit {
                location,
                block,
                target,
                bounds: f.transform.bounds(bounds).translate(projected.offset),
                source,
            };
            if let Some(object) = f.object.as_deref() {
                match object {
                    Object::Table(table) => {
                        if let Some(cell) = table.cells.iter().find(|c| c.bounds.contains(local)) {
                            return Some(hit(Target::Cell(cell.row, cell.column), cell.bounds));
                        }
                    }
                    Object::Image(image) if image.bounds.contains(local) => {
                        return Some(hit(Target::Image, image.bounds));
                    }
                    Object::Vector { bounds, .. } if bounds.contains(local) => {
                        return Some(hit(Target::Image, *bounds));
                    }
                    _ => (),
                }
            }
            if let Some(mut found) = self.reading_hit(f, location, point, local) {
                found.bounds = found.bounds.translate(projected.offset);
                return Some(found);
            }
            for (line, placed) in f.lines.iter().enumerate().rev() {
                let bounds = placed.advance_bounds();
                if !bounds.contains(local) {
                    continue;
                }
                let Some(row) = Row::new(self, LineId { location, line }) else {
                    return Some(hit(Target::Auxiliary(placed.role), bounds));
                };
                let edge = row.nearest(row.axis(point)?)?;
                let caret = row.caret(self, edge)?;
                return Some(Hit { block: row.owner, source: row.range(self)?, ..hit(Target::Text(caret), bounds) });
            }
            if let Some(frame) = &f.callout
                && let Some(l) = frame.header.iter().find(|l| l.advance_bounds().contains(local))
            {
                return Some(hit(Target::Auxiliary(l.role), l.advance_bounds()));
            }
            if f.bounds.contains(local) {
                return Some(hit(Target::Fragment, f.bounds));
            }
        }
        None
    }

    /// One edge for each distinct insertion location on a painted line,
    /// in physical order. Opposing directions can give a byte two edges.
    pub fn carets(&self, id: LineId) -> Option<Vec<Caret>> {
        let row = Row::new(self, id)?;
        let mut edges = row.edges();
        edges.sort_by(|a, b| a.at.total_cmp(&b.at));
        edges.dedup_by(|a, b| a.unit == b.unit && (a.at - b.at).abs() < 1e-8);
        Some(edges.into_iter().filter_map(|edge| row.caret(self, edge)).collect())
    }
}
