//! Exercises laid over a composed page: where each response goes, and the
//! places that cannot be used.
use crate::{
    BlockId, BlockKind, Page, Point, Rect, Snapshot, SourceRange, Transform,
    exercises::Exercise,
    vdt::{ComposedFrame, ComposedPage},
};
use std::sync::Arc;

/// What is wrong with an exercise laid over a page.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum OverlayConcern {
    /// The exercise is in no composed page.
    Outside {
        /// Number of its container in the chapter.
        exercise: usize,
        /// Its identifier.
        anchor: Option<Arc<str>>,
    },
    /// The page has no frame of this name.
    UnknownFrame {
        /// The name that the author gives.
        frame: Arc<str>,
        /// The response. None for the place of the buttons.
        slot: Option<Arc<str>>,
        /// Names of the frames of the page.
        known: Vec<Arc<str>>,
    },
    /// The response has no place, or one that cannot be read.
    NoRegion {
        /// The response.
        slot: Arc<str>,
    },
    /// The place goes on past the edge of the page.
    OutOfPage {
        /// The response.
        slot: Arc<str>,
        /// How far, in millimetres.
        excess_mm: f64,
    },
    /// Two responses share a part of the page.
    Shared {
        /// The later response.
        slot: Arc<str>,
        /// The earlier one.
        with: Arc<str>,
        /// The part that they share, in square millimetres.
        area_mm2: f64,
    },
}
impl OverlayConcern {
    /// The name of the finding in the 1.x report.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Outside { .. } => "overlayOutsideComposedPage",
            Self::UnknownFrame { .. } => "overlayFrameUnknown",
            Self::NoRegion { .. } => "overlayRegionMissing",
            Self::OutOfPage { .. } => "overlayRegionOutOfBounds",
            Self::Shared { .. } => "overlayRegionOverlap",
        }
    }
}

/// One place of an exercise to look at.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayNotice {
    /// What is wrong.
    pub concern: OverlayConcern,
    /// The item that places the response, or the whole exercise.
    pub source: SourceRange,
    /// Zero-based physical page.
    pub page: Option<usize>,
    /// The template and the number of the page in its chapter. None outside
    /// of a composed page.
    pub template: Option<(Arc<str>, usize)>,
}

/// A rectangle of a composed page for one response.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayRegion {
    /// Name of the control, for example `g1` or `q2o3`.
    pub key: String,
    /// Index of the response in [Exercise::slots].
    pub slot: usize,
    /// Zero-based physical page.
    pub page: usize,
    /// The rectangle in the axes of a 1.x page, before `turn`.
    pub flow: Rect,
    /// Turn and scale of the frame in the axes of a 1.x page.
    pub turn: Option<Transform>,
    /// The rectangle on the sheet, before `transform`.
    pub bounds: Rect,
    /// Turn and scale of the frame on the sheet.
    pub transform: Transform,
    /// Written lines that the author puts in it.
    pub lines: Option<f64>,
}

/// An exercise on a composed page that already has its print.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedOverlay<'a> {
    /// The exercise.
    pub exercise: &'a Exercise,
    /// Zero-based physical page of its buttons.
    pub page: usize,
    /// The box of the exercise in the axes of a 1.x page.
    pub flow: Rect,
    /// The box of the exercise on the sheet.
    pub bounds: Rect,
    /// The places of its responses.
    pub regions: Vec<OverlayRegion>,
}

/// A length in document pixels. `whole` is what a percentage refers to.
fn length(token: &str, whole: f64, dpi: f64, em: f64) -> Option<f64> {
    let split = token.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(token.len());
    let (number, unit) = token.split_at(split);
    let digits = number.strip_prefix('-').unwrap_or(number);
    let plain = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if !digits.split_once('.').map_or_else(|| plain(digits), |(a, b)| plain(a) && plain(b)) {
        return None;
    }
    let v: f64 = number.parse().ok()?;
    Some(match unit {
        "mm" => v / 25.4 * dpi,
        "cm" => v / 2.54 * dpi,
        "in" => v * dpi,
        "pt" => v / 72. * dpi,
        "em" => v * em,
        "%" => v / 100. * whole,
        "" | "px" => v,
        _ => return None,
    })
}

/// Reads `x y width height` inside `whole`. With `point`, `x y` is enough
/// and the size can be zero.
fn rect(text: &str, whole: Rect, dpi: f64, em: f64, point: bool) -> Option<Rect> {
    let tokens: Vec<_> = text.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).collect();
    if tokens.len() != 4 && !(point && tokens.len() == 2) {
        return None;
    }
    let read = |i: usize, whole| tokens.get(i).map_or(Some(0.), |t| length(t, whole, dpi, em));
    let (x, y) = (read(0, whole.width)?, read(1, whole.height)?);
    let (w, h) = (read(2, whole.width)?, read(3, whole.height)?);
    (point || w > 0. && h > 0.).then(|| Rect::new(whole.x + x, whole.y + y, w.max(0.), h.max(0.)))
}

fn round(v: f64) -> f64 {
    (v * 10. + 0.5).floor() / 10.
}

/// The sides of one page fence, on a page or on two that face each other.
struct Sides<'a> {
    book: &'a Snapshot,
    placed: Vec<(&'a Page, &'a ComposedPage)>,
    frames: Vec<(&'a Page, &'a ComposedFrame)>,
    taken: Vec<(usize, Footprint, Arc<str>)>,
    dpi: f64,
    em: f64,
}

/// An axis-aligned field only needs its bounds. For an oblique field
/// the empty corners of those bounds must not count as shared area.
struct Footprint {
    bounds: Rect,
    oblique: Option<[Point; 4]>,
}

impl Footprint {
    fn new(flow: Rect, turn: Option<Transform>) -> Self {
        let map = turn.unwrap_or(Transform::IDENTITY);
        let [a, b, c, d, ..] = map.0;
        let straight = (b == 0. && c == 0.) || (a == 0. && d == 0.);
        let oblique = (!straight).then(|| crate::comics::corners(flow).map(|p| map.apply(p)));
        Self { bounds: map.bounds(flow), oblique }
    }

    fn shared(&self, other: &Self) -> f64 {
        let Some(r) = self.bounds.intersection(other.bounds) else { return 0. };
        if r.width <= 0.5 || r.height <= 0.5 {
            return 0.;
        }
        if self.oblique.is_none() && other.oblique.is_none() {
            return r.width * r.height;
        }
        let corners = |f: &Self| f.oblique.unwrap_or_else(|| crate::comics::corners(f.bounds));
        crate::comics::shared_area(&corners(self), &corners(other))
    }
}

/// A place in the axes of 1.x and on the sheet.
struct Place<'a> {
    page: &'a Page,
    flow: Rect,
    turn: Option<Transform>,
    bounds: Rect,
    transform: Transform,
}

impl<'a> Sides<'a> {
    fn new(book: &'a Snapshot, placed: Vec<(&'a Page, &'a ComposedPage)>) -> Self {
        let mut frames: Vec<(&Page, &ComposedFrame)> = vec![];
        for (page, composed) in &placed {
            for f in composed.frames.iter().filter(|f| f.facing.is_none()) {
                if !frames.iter().any(|(_, known)| known.name == f.name) {
                    frames.push((page, f));
                }
            }
        }
        let styles = book.styles();
        Self { book, placed, frames, taken: vec![], dpi: styles.page.dpi, em: styles.body.text.size }
    }
    fn trim(&self, page: &Page) -> Rect {
        page.flow_axes(&self.book.styles().page).bounds(page.trim)
    }
    /// A rectangle of the page itself.
    fn sheet(&self, page: &'a Page, flow: Rect) -> Place<'a> {
        let back = page.flow_axes(&self.book.styles().page).inverse().unwrap_or(Transform::IDENTITY);
        Place { page, flow, turn: None, bounds: back.bounds(flow), transform: Transform::IDENTITY }
    }
    /// The whole of a frame, before its text is made larger or smaller, or a
    /// part of it.
    fn within(&self, name: &str, part: Option<&str>) -> Option<Option<Place<'a>>> {
        let &(page, frame) = self.frames.iter().find(|(_, f)| *f.name == *name)?;
        let style = &self.book.styles().page;
        let (axes, angle) = frame.exchange_on(style, page.trim);
        let outer = axes.bounds(frame.rect);
        let whole = Rect::new(outer.x, outer.y, outer.width / frame.scale, outer.height / frame.scale);
        let flow = match part {
            Some(text) => match rect(text, whole, self.dpi, self.em, false) {
                Some(flow) => flow,
                None => return Some(None),
            },
            None => whole,
        };
        let scale = Transform::scale_about(outer.origin(), frame.scale);
        let turned = angle % 360. != 0.;
        let turn = if turned { scale.then(Transform::rotation(angle.to_radians(), outer.center())) } else { scale };
        let back = frame.exchange_content_on(style, page.trim).inverse().unwrap_or(Transform::IDENTITY);
        let turn = (turned || frame.scale != 1.).then_some(turn);
        Some(Some(Place { page, flow, turn, bounds: back.bounds(flow), transform: frame.content_transform }))
    }
    fn known(&self) -> Vec<Arc<str>> {
        self.frames.iter().map(|(_, f)| f.name.clone()).collect()
    }
    /// Notes a region, and what it does to the others.
    fn take(&mut self, place: &Place<'_>, slot: &Arc<str>) -> Vec<OverlayConcern> {
        let page = place.page;
        let field = Footprint::new(place.flow, place.turn);
        let flow = field.bounds;
        let mut out = vec![];
        let trim = self.trim(page);
        let mm = self.dpi / 25.4;
        let over = [trim.x - flow.x, trim.y - flow.y, flow.right() - trim.right(), flow.bottom() - trim.bottom()];
        let excess = over.into_iter().fold(f64::NEG_INFINITY, f64::max);
        if excess > 0.5 {
            out.push(OverlayConcern::OutOfPage { slot: slot.clone(), excess_mm: round(excess / mm) });
        }
        for (_, other, with) in self.taken.iter().filter(|(n, ..)| *n == page.index) {
            let area = field.shared(other);
            if area > 4. {
                let area_mm2 = round(area / (mm * mm));
                out.push(OverlayConcern::Shared { slot: slot.clone(), with: with.clone(), area_mm2 });
            }
        }
        self.taken.push((page.index, field, slot.clone()));
        out
    }
    fn place(&mut self, ex: &'a Exercise, notices: &mut Vec<OverlayNotice>) -> Option<PlacedOverlay<'a>> {
        let overlay = ex.overlay.as_ref()?;
        let chapter = self.book.chapter(ex.start.chapter)?;
        let whole = ex.source(chapter)?;
        let &(first, composed) = self.placed.first()?;
        let template = Some((composed.template.clone(), composed.index));
        let mut target = first;
        let mut regions: Vec<OverlayRegion> = vec![];
        for r in &overlay.regions {
            let slot: Arc<str> = r.key.as_str().into();
            let source = r.block.and_then(|id| chapter.range(id.index)).unwrap_or(whole);
            let mut tell = |concern, page: usize| {
                notices.push(OverlayNotice { concern, source, page: Some(page), template: template.clone() });
            };
            let missing = OverlayConcern::NoRegion { slot: slot.clone() };
            let place = if let Some(at) = &r.at {
                let name = at.strip_prefix('#').unwrap_or(at);
                match self.within(name, r.rect.as_deref()) {
                    Some(Some(place)) => place,
                    Some(None) => {
                        let page = self.frames.iter().find(|(_, f)| *f.name == *name).map_or(first, |(p, _)| p);
                        tell(missing, page.index);
                        continue;
                    }
                    None => {
                        let (frame, known) = (name.into(), self.known());
                        tell(OverlayConcern::UnknownFrame { frame, slot: Some(slot), known }, first.index);
                        continue;
                    }
                }
            } else {
                let read = r.rect.as_deref().and_then(|t| rect(t, self.trim(first), self.dpi, self.em, false));
                let Some(flow) = read else {
                    tell(missing, first.index);
                    continue;
                };
                self.sheet(first, flow)
            };
            target = place.page;
            for concern in self.take(&place, &slot) {
                tell(concern, target.index);
            }
            regions.push(OverlayRegion {
                key: r.key.clone(),
                slot: r.slot,
                page: target.index,
                flow: place.flow,
                turn: place.turn,
                bounds: place.bounds,
                transform: place.transform,
                lines: r.lines,
            });
        }
        // The buttons of the exercise: around its responses, or where the
        // author asks for them.
        // The group is axis aligned and has no matrix of its own.
        // Each page gets only its own responses.
        let mut held = regions
            .iter()
            .filter(|r| r.page == target.index)
            .map(|r| r.turn.map_or(r.flow, |turn| turn.bounds(r.flow)));
        let around = held.next().map(|r| held.fold(r, Rect::union));
        let around = around.map(|r| Rect::new(r.x, r.y, r.width.max(1.), r.height.max(1.)));
        let mut place = self.sheet(target, around.unwrap_or_else(|| self.trim(target)));
        if let Some(name) = overlay.bar.as_deref().and_then(|b| b.strip_prefix('#')) {
            if let Some(Some(frame)) = self.within(name, None) {
                place = frame;
            } else {
                let concern = OverlayConcern::UnknownFrame { frame: name.into(), slot: None, known: self.known() };
                notices.push(OverlayNotice { concern, source: whole, page: Some(target.index), template });
            }
        } else if let Some(bar) = &overlay.bar
            && let Some(flow) = rect(bar, self.trim(target), self.dpi, self.em, true)
        {
            place = self.sheet(target, flow);
        }
        let flow = place.turn.map_or(place.flow, |turn| turn.bounds(place.flow));
        let bounds = place.transform.bounds(place.bounds);
        Some(PlacedOverlay { exercise: ex, page: place.page.index, flow, bounds, regions })
    }
}

/// The fence of the composed page around a block.
fn fence(book: &Snapshot, id: BlockId) -> Option<usize> {
    let chapter = book.chapter(id.chapter)?;
    let page = |n: &str| n == "composedPage";
    (0..id.index).rev().find_map(|index| match &chapter.block(index)?.kind {
        BlockKind::Begin(n) if page(n) => Some(Some(index)),
        BlockKind::End(n) if page(n) => Some(None),
        _ => None,
    })?
}

impl Snapshot {
    /// The exercises laid over the composed pages, with the place of each
    /// response, and what is wrong with them.
    pub fn overlays(&self) -> (Vec<PlacedOverlay<'_>>, Vec<OverlayNotice>) {
        let (mut out, mut notices) = (vec![], vec![]);
        let mut inside: Vec<(BlockId, Vec<&Exercise>)> = vec![];
        for ex in self.exercises().all().iter().filter(|e| e.overlay.is_some()) {
            if let Some(index) = fence(self, ex.start) {
                let first = BlockId { index, ..ex.start };
                match inside.last_mut().filter(|(id, _)| *id == first) {
                    Some((_, list)) => list.push(ex),
                    None => inside.push((first, vec![ex])),
                }
            } else if let Some(source) = self.chapter(ex.start.chapter).and_then(|c| ex.source(c)) {
                let concern = OverlayConcern::Outside { exercise: ex.id, anchor: ex.anchor.as_deref().map(Into::into) };
                notices.push(OverlayNotice { concern, source, page: None, template: None });
            }
        }
        if inside.is_empty() {
            return (out, notices);
        }
        let mut sheets: Vec<Vec<(&Page, &ComposedPage)>> = inside.iter().map(|_| vec![]).collect();
        for page in self.pages() {
            let Some(composed) = page.composed.as_deref().filter(|c| c.continuation == 0) else { continue };
            if let Some(at) = inside.iter().position(|(first, _)| *first == composed.first) {
                sheets[at].push((page, composed));
            }
        }
        for ((_, list), placed) in inside.into_iter().zip(sheets) {
            let mut sides = Sides::new(self, placed);
            out.extend(list.into_iter().filter_map(|ex| sides.place(ex, &mut notices)));
        }
        (out, notices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rotated_field_leaves_the_corners_of_its_bounds_clear() {
        let area = Rect::new(-5., -5., 10., 10.);
        let turn = Transform::rotation(45_f64.to_radians(), Point::ZERO);
        let diamond = Footprint::new(area, Some(turn));
        let corner = Footprint::new(Rect::new(5., 5., 2., 2.), None);
        let half = Footprint::new(Rect::new(0., -10., 10., 20.), None);
        assert!(diamond.bounds.intersection(corner.bounds).is_some());
        assert_eq!(diamond.shared(&corner), 0.);
        assert!((half.shared(&diamond) - 50.).abs() < 1e-8);
        let smaller = Footprint::new(area, Some(turn.then(Transform::scale_about(Point::ZERO, 0.7))));
        assert!((diamond.shared(&smaller) - 49.).abs() < 1e-8);
        assert!((smaller.shared(&diamond) - 49.).abs() < 1e-8);
    }
}
