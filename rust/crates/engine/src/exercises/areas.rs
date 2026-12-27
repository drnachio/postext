//! Queries for writing boxes, puzzle cells and inline controls.
use super::{Exercise, Kind, Slot, SlotKind};
use crate::utf16::Utf16 as _;
use crate::{
    BlockId, Color, Location, PathElement, Point, Rect, Result, Selection, Snapshot, Transform,
    paint::{self, Shape},
    vdt::{LineRole, Object},
};
use std::{collections::BTreeMap, sync::Arc};

/// Guides on a response area.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Paper {
    /// Empty area.
    Plain,
    /// Ruled lines.
    Lines,
    /// Dot leaders.
    Dots,
    /// Squared paper.
    Grid,
    /// Primary and secondary rulings.
    Seyes,
    /// Chinese square with cross guides.
    Tianzige,
    /// A border around the writing area.
    Box,
}
impl Paper {
    pub(super) fn parse(s: &str) -> Self {
        match s {
            "none" => Self::Plain,
            "dots" => Self::Dots,
            "box" => Self::Box,
            "grid" => Self::Grid,
            "seyes" => Self::Seyes,
            "tianzige" => Self::Tianzige,
            _ => Self::Lines,
        }
    }
}
/// A printed writing or response box. The container also exposes the
/// individual cells, text runs and baselines as a native table.
#[derive(Clone, Debug, PartialEq)]
pub struct AnswerBox {
    /// Chapter-local identifier in the portable player contract.
    pub id: usize,
    /// Opening fence of the exercise.
    pub exercise: BlockId,
    /// Kind of exercise containing this box.
    pub kind: Kind,
    /// Ink used for pointers and matching dots.
    pub ink: Color,
    pub(crate) layers: Arc<[Layer]>,
}
impl AnswerBox {
    /// Its paths as shapes, from the corner of the box.
    pub(crate) fn shapes(&self) -> impl Iterator<Item = Shape> {
        self.layers.iter().map(|layer| {
            let line = |width: f64, dash: &[f64]| paint::Pen {
                color: layer.color,
                width,
                dash: dash.into(),
                cap: paint::Cap::Butt,
                join: paint::Join::Miter,
            };
            let (fill, pen) = match layer.pen {
                Pen::Fill => (Some(paint::Ink::Solid(layer.color)), None),
                Pen::Stroke(width) => (None, Some(line(width, &[]))),
                Pen::Dashed(width, pattern) => (None, Some(line(width, &pattern))),
            };
            let (path, blend) = (layer.path.clone(), paint::Blend::Normal);
            Shape { path, fill, winding: paint::Winding::NonZero, pen, opacity: 1., blend }
        })
    }
}
/// One path of a drawn part, under its letters.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layer {
    pub path: Arc<[PathElement]>,
    pub color: Color,
    pub pen: Pen,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pen {
    Fill,
    Stroke(f64),
    /// Width, then the lengths of a dash and of the space after it.
    Dashed(f64, [f64; 2]),
}
/// Physical control or part of a control. Long blanks may appear in
/// several lines. A word search stores the extent of the entire board.
#[derive(Clone, Copy, Debug)]
pub struct Field<'a> {
    /// Owning logical slot.
    pub slot: &'a Slot,
    /// One control relative to the exercise. Choice options have separate keys.
    pub key: &'a str,
    /// Physical page and fragment.
    pub location: Location,
    /// Axis-aligned extent in page pixels, after the fragment transform.
    pub bounds: Rect,
    /// Size of the text around the control, in page pixels.
    pub size: f64,
}
impl Snapshot {
    /// Resolve the response controls of the exercise containing this block.
    /// No other exercise or chapter is traversed.
    pub fn fields(&self, block: BlockId) -> Result<Vec<Field<'_>>> {
        let Some(ex) = self.exercises().at(block) else { return Ok(vec![]) };
        self.answer_fields(ex)
    }
    fn answer_fields<'a>(&'a self, ex: &'a Exercise) -> Result<Vec<Field<'a>>> {
        let mut areas = BTreeMap::new();
        for index in ex.start.index..ex.end {
            for &location in self.locations(BlockId { index, ..ex.start }) {
                if let Some(fragment) = self.fragment(location)
                    && let Some(Object::Table(t)) = fragment.object.as_deref()
                    && let Some(a) = &t.answer
                {
                    areas.insert(a.id, (location, fragment.transform, t));
                }
            }
        }
        let printed = self.printed_fields(ex);
        let body = self.styles().body.text.size;
        let mut out = vec![];
        let mut cursors = BTreeMap::new();
        for slot in &ex.slots {
            let area =
                slot.area.or_else(|| (slot.kind == SlotKind::Pair).then(|| ex.grids.first().map(|g| g.area)).flatten());
            if let Some((location, transform, table)) = area.and_then(|a| areas.get(&a)) {
                let cell = slot.cell.or_else(|| {
                    if slot.kind != SlotKind::Pair {
                        return None;
                    }
                    Some([slot.key.strip_prefix('p')?.parse::<usize>().ok()?.checked_sub(1)?, 0])
                });
                let bounds =
                    cell.and_then(|[r, c]| table.cells.get(table.columns * r + c)).map_or(table.bounds, |c| c.bounds);
                out.push(Field {
                    slot,
                    key: &slot.key,
                    location: *location,
                    bounds: transform.bounds(bounds),
                    size: body,
                });
                continue;
            }
            // Print can have one box for the sign, not one for each answer.
            let one = printed.get(slot.key.as_str()).filter(|_| slot.kind == SlotKind::TrueFalse);
            if let Some(chips) = one {
                let field = |&(location, bounds, size)| Field { slot, key: &slot.key, location, bounds, size };
                out.extend(chips.iter().map(field));
                continue;
            }
            for (index, place) in slot.places.iter().enumerate() {
                if let Some(chips) = printed.get(place.key.as_str()) {
                    let field = |&(location, bounds, size)| Field { slot, key: &place.key, location, bounds, size };
                    out.extend(chips.iter().map(field));
                    continue;
                }
                let size = self.paragraph_style(place.block).map_or(body, |s| s.text.size);
                if let Some(span) = place.span
                    && let Some(b) = self.block(place.block)
                    && let Some((run, text)) = b.text.runs().nth(span)
                {
                    let mut range = run.range.clone();
                    if slot.kind == SlotKind::Mark && slot.correct.is_empty() {
                        let offset = cursors.entry((place.block, span)).or_insert(0);
                        if let Some(i) = text[*offset..].find(&place.label) {
                            let from = *offset + i;
                            *offset = from + place.label.len();
                            range.start += text[..from].utf16_len();
                            range.end = range.start + place.label.utf16_len();
                        }
                    }
                    if let Some(source) = b.text.original_range(range).and_then(|r| self.source_units(place.block, r)) {
                        for h in self.highlights(&[Selection::from(source)])?.into_iter().filter(|h| h.line.is_some()) {
                            let bounds = if slot.kind == SlotKind::Choice {
                                portion(h.bounds, index, slot.places.len(), self.styles().body.writing.vertical())
                            } else {
                                h.bounds
                            };
                            out.push(Field { slot, key: &place.key, location: h.location, bounds, size });
                        }
                        continue;
                    }
                }
                for &location in self.locations(place.block) {
                    let Some(f) = self.fragment(location) else { continue };
                    if f.object.is_some() || f.first_line != 0 {
                        continue;
                    }
                    let line = f.lines.iter().find(|l| l.role == LineRole::Marker).or_else(|| f.lines.first());
                    let Some(l) = line else { continue };
                    let mut bounds = l.advance_bounds();
                    if slot.kind == SlotKind::TrueFalse {
                        bounds = portion(bounds, index, slot.places.len(), l.line.writing.vertical())
                    }
                    out.push(Field { slot, key: &place.key, location, bounds: f.transform.bounds(bounds), size });
                }
            }
        }
        Ok(out)
    }
    /// The boxes that print has for the answers, by the key of each. Such a
    /// box says where the answer goes better than the text around it.
    fn printed_fields<'a>(&'a self, ex: &Exercise) -> BTreeMap<&'a str, Vec<(Location, Rect, f64)>> {
        let mut out = BTreeMap::<_, Vec<_>>::new();
        for index in ex.start.index..ex.end {
            for &location in self.locations(BlockId { index, ..ex.start }) {
                let Some(f) = self.fragment(location) else { continue };
                for line in f.lines.iter() {
                    for run in line.line.runs.iter() {
                        let Some(chip) = run.chip.as_deref() else { continue };
                        let Some(key) = chip.attrs.get(super::print::SLOT) else { continue };
                        let at = chip
                            .placement(run.start, line.line.baseline, line.line.writing.vertical())
                            .then(Transform::translation(line.origin()))
                            .then(f.transform);
                        out.entry(key.as_str()).or_default().push((location, at.bounds(chip.bounds()), chip.size));
                    }
                }
            }
        }
        out
    }
    /// Locate an answer cell or inline response at a point in page coordinates.
    pub fn field_at(&self, page: usize, point: Point) -> Option<Field<'_>> {
        let mut last = None;
        for f in self.page(page)?.fragments.iter().rev() {
            if !f.paint_bounds().contains(point) {
                continue;
            }
            let Some(ex) = self.exercises().at(f.block) else { continue };
            if last == Some(ex.start) {
                continue;
            }
            last = Some(ex.start);
            if let Some(v) =
                self.answer_fields(ex).ok()?.into_iter().find(|v| v.location.page == page && v.bounds.contains(point))
            {
                return Some(v);
            }
        }
        None
    }
}
fn portion(mut r: Rect, i: usize, n: usize, vertical: bool) -> Rect {
    if vertical {
        r.height /= n as f64;
        r.y += i as f64 * r.height;
    } else {
        r.width /= n as f64;
        r.x += i as f64 * r.width;
    }
    r
}
