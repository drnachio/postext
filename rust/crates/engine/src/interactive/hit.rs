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
    /// Words that a figure sets on its picture, by their number.
    Label(usize),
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

// A sum of advances can put the center of the returned stroke a
// few floating-point steps outside the exact inset used for layout.
fn near_edge(r: Rect, p: Point) -> bool {
    let inside = |at: f64, lo: f64, hi: f64| {
        let tol = 8. * f64::EPSILON * lo.abs().max(hi.abs()).max(1.);
        at >= lo - tol && at <= hi + tol
    };
    inside(p.x, r.x, r.right()) && inside(p.y, r.y, r.bottom())
}

// A line may overrun a physical sheet. Its original geometry remains
// addressable through source queries and nearest-caret drag operations.
fn on_sheet(page: &crate::Page, point: Point) -> bool {
    if page.facing_page().is_some() { page.bleed.contains(point) } else { near_edge(page.bounds, point) }
}

fn finite(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

// The last printed letter can precede both closing Markdown and a
// trimmed suffix. Its shaped cluster remains unchanged. This interval
// is used only when interpreting a chapter insertion address.
#[derive(Clone, Copy)]
struct Gap {
    printed: usize,
    after: usize,
    terminal: bool,
    code: bool,
}

fn prose_gap(block: &crate::Block, unit: usize) -> Option<Gap> {
    use crate::{BlockKind, Inline};
    if !matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading(_) | BlockKind::Quote | BlockKind::ListItem(..))
    {
        return None;
    }
    let text = &block.text;
    // The span starting exactly at the requested offset belongs to
    // the downstream side. Look for its logical predecessor.
    let index = text.spans.partition_point(|s| text.original(s.range.start).is_some_and(|n| n < unit));
    let span = text.spans.get(index.checked_sub(1)?)?;
    if span.replacement.is_some() || !matches!(span.role, Inline::Text | Inline::Link(_) | Inline::Code) {
        return None;
    }
    let limit = span.range.end;
    let terminal = limit == text.units();
    if !terminal && span.role == Inline::Text && span.marks == Default::default() {
        return None;
    }
    let after = if terminal { block.length.utf16 } else { text.original(limit)? };
    if unit > after || text.escape_at(limit).is_some() {
        return None;
    }
    let last = limit.checked_sub(1)?;
    if text.original(last)? + 1 >= after {
        return None;
    }
    let printed = text.original_range(last..limit)?.end;
    (printed < after && unit >= printed).then_some(Gap {
        printed,
        after,
        terminal,
        code: matches!(span.role, Inline::Code),
    })
}

impl Row<'_> {
    fn prose(self) -> bool {
        self.base == 0 && self.line.role == LineRole::Body && self.f.generated.is_none()
    }
    fn clicked(self, view: &Snapshot, mut edge: super::cells::Edge) -> Option<Caret> {
        if self.prose()
            && edge.side == Affinity::Upstream
            && let Some(gap) = view.block(self.owner).and_then(|b| prose_gap(b, edge.unit))
            && gap.printed == edge.unit
            && gap.after <= self.line.line.source.end
            && !(gap.code && !self.line.line.code_boxes().is_empty())
        {
            edge.unit = gap.after;
        }
        self.caret(view, edge)
    }
}

impl Snapshot {
    /// Find a character edge by its position in original Markdown. Inside
    /// markup the nearest real character edge is used. At a wrap or bidi
    /// boundary affinity selects the preceding or following visual run.
    /// A closing delimiter or trimmed suffix can share a stroke with the
    /// last printed letter. An upstream lookup retains the requested
    /// source offset there without extending the glyph's source range.
    pub fn caret(&self, position: Position, side: Affinity) -> Option<Caret> {
        let id = self.block_at(position)?;
        let unit = self.offset(position).ok()?.utf16 - self.source(id)?.start.utf16;
        let alias = self
            .block(id)
            .and_then(|block| prose_gap(block, unit))
            .filter(|gap| unit > gap.printed && (side == Affinity::Upstream || unit < gap.after || gap.terminal));
        let mut best = None;
        let mut score = (usize::MAX, true);
        for location in self.text_locations(id) {
            let fragment = self.fragment(location)?;
            for (line, placed) in fragment.positioned_lines().enumerate() {
                let Some(row) = Row::new(self, LineId { location, line }) else { continue };
                if row.owner != id {
                    continue;
                }
                if !placed.role.is_text() {
                    let field = fragment
                        .callout
                        .as_ref()
                        .and_then(|frame| frame.origin(placed.role))
                        .map(|w| &w.source)
                        .or_else(|| self.figure_line(fragment, placed.role).map(|(_, w)| &w.source));
                    if !field.is_some_and(|r| (r.start..=r.end).contains(&unit)) {
                        continue;
                    }
                }
                let range = &placed.line.source;
                let bound =
                    (row.base + range.start).saturating_sub(unit).max(unit.saturating_sub(row.base + range.end));
                if bound > score.0 {
                    continue;
                }
                for mut edge in row.edges() {
                    if edge.side == Affinity::Upstream
                        && row.prose()
                        && alias.is_some_and(|gap| gap.printed == edge.unit)
                        && unit <= range.end
                    {
                        edge.unit = unit;
                    }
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

    /// Insertion point inside a text block on this page. Choose a line
    /// on the block axis before looking for the closest inline edge.
    /// Margins and the gap between columns do not select a block.
    /// The trailing edge of prose resolves to the insertion point after
    /// closing markup and trimmed whitespace owned by that line. A padded
    /// code label keeps clicks inside its editable text.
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
        for line in (0..f.line_count()).rev() {
            let placed = f.positioned_line(line)?;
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
        if inside && !on_sheet(p, point) {
            return None;
        }
        let mut best = None;
        let mut margin = None;
        let mut distance = f64::INFINITY;
        for projected in self.projected_fragments(page)?.rev() {
            let location = projected.location;
            let f = projected.fragment;
            let point = point - projected.offset;
            if f.positioned_lines().any(|l| !l.line.readings().is_empty())
                && let Some(local) = f.transform.inverse().map(|m| m.apply(point))
                && let Some(Hit { target: Target::Text(caret), .. }) = self.reading_hit(f, location, point, local)
            {
                return Some(caret);
            }
            let local = if inside {
                let Some(inverse) = f.transform.inverse() else { continue };
                let local = inverse.apply(point);
                // Raised letters and hung opening punctuation can sit
                // outside the column. Their advances remain editable.
                if !f.bounds.contains(local)
                    && !(f.callout.is_some() && f.positioned_lines().any(|l| l.advance_bounds().contains(local)))
                    && !p.heading_band(location.fragment).is_some_and(|band| {
                        band.bounds.contains(local) || f.lines.iter().any(|l| l.advance_bounds().contains(local))
                    })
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
                    let roundoff = near_edge(f.bounds, local);
                    if margin.is_none()
                        && let Some(line) = f.lines.iter().position(|l| {
                            l.role.is_text()
                                && ((roundoff && near_edge(l.advance_bounds(), local))
                                    || (l.line.hanging_advance > 0.
                                        || (l.line.alignment > 0. && l.line.letter_spacing + l.line.tracking > 0.))
                                        && l.advance_bounds().expand(1e-8).contains(local))
                        })
                    {
                        margin = Some((LineId { location, line }, point));
                    }
                    continue;
                }
                Some(local)
            } else {
                None
            };
            for (line, l) in f.positioned_lines().enumerate() {
                if !l.role.is_text()
                    && (Row::new(self, LineId { location, line }).is_none()
                        || local.is_some_and(|p| !l.advance_bounds().contains(p)))
                {
                    continue;
                }
                let mut bounds = f.transform.bounds(l.advance_bounds());
                if let Some(clip) = clip {
                    let Some(visible) = bounds.translate(projected.offset).intersection(clip) else { continue };
                    bounds = visible.translate(Point::ZERO - projected.offset);
                }
                // The blank end of a short line belongs to that line.
                // Keep physical distance for free dragging and ink-only
                // targets, including a raised initial spanning several rows.
                let d = if l.line.is_on_path() {
                    let Some(inverse) = f.transform.inverse() else { continue };
                    let p = inverse.apply(point) - l.origin();
                    let Some((_, distance)) = l.line.path_projection(p, inside) else { continue };
                    distance * f.transform.factor().powi(2)
                } else if let Some(p) = local
                    && l.role == LineRole::Body
                {
                    let band = l.advance_bounds();
                    let axis =
                        if l.line.writing.vertical() { Point::new(p.x, band.y) } else { Point::new(band.x, p.y) };
                    band.distance_squared(axis)
                } else {
                    bounds.distance_squared(point)
                };
                if d < distance {
                    best = Some((LineId { location, line }, point));
                    distance = d
                }
            }
        }
        let (id, point) = best.or(margin)?;
        let row = Row::new(self, id)?;
        let axis = row.axis(point)?;
        let edge = if inside { row.pointed(axis) } else { row.nearest(axis) }?;
        row.clicked(self, edge)
    }

    /// Test the topmost object or line at a point in physical page pixels.
    /// Use nearest_caret for nearest-text behavior in a margin or gutter.
    pub fn hit_test(&self, page: usize, point: Point) -> Option<Hit> {
        let p = self.page(page)?;
        if !finite(point) || !on_sheet(p, point) {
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
            if let Some(band) = p.heading_band(location.fragment) {
                // Later graphics can cover earlier text. Resolve from the
                // front, then fall through to the regular glyph query.
                for (i, e) in band.elements.iter().enumerate().rev() {
                    if !e.bounds.contains(local) {
                        continue;
                    }
                    use crate::vdt::HeadingContent;
                    match &e.content {
                        HeadingContent::Image(_) => return Some(hit(Target::Image, e.bounds)),
                        HeadingContent::Text { lines, .. } => {
                            if f.lines[lines.clone()].iter().any(|l| l.advance_bounds().contains(local)) {
                                break;
                            }
                            if let Some(source) = self.heading_element_source(location, i) {
                                return Some(Hit { source, ..hit(Target::Fragment, e.bounds) });
                            }
                        }
                        HeadingContent::Box(panel) if panel.fill.a == 0 => continue,
                        _ => return Some(hit(Target::Fragment, e.bounds)),
                    }
                }
            }
            if let Some(Object::Image(image)) = f.object.as_deref()
                && let Some(found) = self.label_hit(image, local)
            {
                let (bounds, source) = (f.transform.bounds(found.bounds).translate(projected.offset), found.source);
                return Some(Hit { location, bounds, source, ..found });
            }
            if let Some(object) = f.object.as_deref() {
                match object {
                    Object::Table(table) => {
                        if let Some(cell) = table.cells.iter().find(|c| c.bounds.contains(local)) {
                            return Some(hit(Target::Cell(cell.row, cell.column), cell.bounds));
                        }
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
            for line in (0..f.line_count()).rev() {
                let placed = f.positioned_line(line)?;
                let bounds = placed.advance_bounds();
                if !bounds.contains(local)
                    || (placed.line.is_on_path()
                        && placed.line.path_projection(local - placed.origin(), true).is_none())
                {
                    continue;
                }
                let Some(row) = Row::new(self, LineId { location, line }) else {
                    return Some(hit(Target::Auxiliary(placed.role), bounds));
                };
                let edge = row.pointed(row.axis(point)?)?;
                let caret = row.clicked(self, edge)?;
                return Some(Hit { block: row.owner, source: row.range(self)?, ..hit(Target::Text(caret), bounds) });
            }
            // A plate is painted first, then its band, then the caption and
            // note. Walk back through those layers so the fields remain editable.
            if let Some(&(band, color)) = f.caption_background.as_deref()
                && color.a != 0
                && band.contains(local)
            {
                return Some(hit(Target::Fragment, band));
            }
            if let Some(Object::Image(image)) = f.object.as_deref()
                && image.bounds.contains(local)
            {
                return Some(hit(Target::Image, image.bounds));
            }
            if f.bounds.contains(local) {
                return Some(hit(Target::Fragment, f.bounds));
            }
        }
        None
    }

    /// The topmost label at a point, on the axes that hold the picture.
    fn label_hit(&self, image: &crate::vdt::Image, local: Point) -> Option<Hit> {
        let labels = image.labels.as_ref()?;
        let origin = image.bounds.origin();
        let label = labels.items.iter().rev().find(|label| {
            label.placement(origin).inverse().is_some_and(|back| label.extent().contains(back.apply(local)))
        })?;
        Some(Hit {
            location: Location { page: 0, fragment: 0 },
            block: labels.owner,
            target: Target::Label(label.index),
            bounds: label.placement(origin).bounds(label.extent()),
            source: self.label_source(labels.owner, label.index)?,
        })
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
