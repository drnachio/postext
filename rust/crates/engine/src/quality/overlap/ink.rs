//! What a frame of a composed page paints, as boxes on its sheet.
use crate::{
    Color, Document, Page, PlacedLine, Point, Rect, Snapshot, Transform,
    vdt::{BoxPaint, ComposedFrame, HeadingContent, HeadingElement, Image, LineRole, Object},
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// A line of the body, which goes round a frame that pushes it.
    Line,
    /// Words that keep their place: a caption, a tab, a title.
    Fixed,
    Picture,
    Fill,
}
impl Kind {
    pub fn text(self) -> bool {
        matches!(self, Self::Line | Self::Fixed)
    }
}

/// A piece of ink, in the axes of the check.
#[derive(Clone, Debug)]
pub(super) struct Ink {
    pub bounds: Rect,
    pub kind: Kind,
    /// The words, or the identifier of a picture or a table.
    pub text: Arc<str>,
    /// Hides what is under it. An outline hides a hairline.
    pub covers: bool,
    /// Where a picture with an outline is opaque.
    pub shape: Option<Arc<[Rect]>>,
}
impl Ink {
    pub fn moved(&self, by: Point) -> Self {
        let shape = self.shape.as_ref().map(|s| s.iter().map(|r| r.translate(by)).collect());
        Self { bounds: self.bounds.translate(by), shape, ..self.clone() }
    }
}

/// Dark enough to hide what lies under it.
fn opaque(c: Color) -> bool {
    c.a >= 0x80
}

struct Pen<'a> {
    doc: &'a Document,
    frame: &'a ComposedFrame,
    /// From the page to the axes of the check.
    to: Transform,
    out: Vec<Ink>,
}
impl Pen<'_> {
    /// A box on the page. Of a frame that holds too much, the part that is
    /// painted.
    fn on_page(&self, r: Rect, map: Transform) -> Option<Rect> {
        let f = self.frame;
        if f.overflow <= 0.5 {
            return Some(map.bounds(r));
        }
        if f.rotate == 0. {
            return map.bounds(r).intersection(f.rect);
        }
        let own = if map == f.content_transform { f.exchange_surface(f.rect) } else { f.rect };
        Some(map.bounds(r.intersection(own)?))
    }
    fn add(&mut self, r: Rect, map: Transform, kind: Kind, text: &str, covers: bool) {
        if let Some(r) = self.on_page(r, map) {
            self.out.push(Ink { bounds: self.to.bounds(r), kind, text: text.into(), covers, shape: None });
        }
    }
    fn fill(&mut self, r: Rect, map: Transform, c: Color) {
        if opaque(c) {
            self.add(r, map, Kind::Fill, "", true);
        }
    }
    fn paint(&mut self, r: Rect, map: Transform, paint: &BoxPaint) {
        if opaque(paint.fill) {
            self.add(r, map, Kind::Fill, "", true);
        } else if paint.border > 0. && paint.stroke.a > 0 {
            self.add(r, map, Kind::Fill, "", false);
        }
    }
    fn fixed(&mut self, line: &PlacedLine, map: Transform) {
        if let Some(r) = lettering(line) {
            self.add(r, map, Kind::Fixed, line.text(), true);
        }
    }
    fn picture(&mut self, image: &Image, map: Transform) {
        self.add(image.bounds, map, Kind::Picture, &image.id, true);
        if image.video.is_some() {
            return;
        }
        let rows = self.doc.resource(&image.id).and_then(|r| crate::layout::picture_rows(r.metadata(), image));
        let Some(rows) = rows else { return };
        let shape = rows.into_iter().filter_map(|r| Some(self.to.bounds(self.on_page(r, map)?))).collect();
        if let Some(ink) = self.out.last_mut().filter(|i| i.kind == Kind::Picture) {
            ink.shape = Some(shape);
        }
    }
    fn design(&mut self, elements: &[HeadingElement], lines: &[PlacedLine], map: Transform) {
        for e in elements {
            let map = e.effect.as_ref().map_or(map, |x| x.rotation(e.bounds).then(map));
            match &e.content {
                HeadingContent::Box(paint) => self.paint(e.bounds, map, paint),
                HeadingContent::Rule(c) => self.fill(e.bounds, map, *c),
                HeadingContent::Image(image) => self.add(image.bounds, map, Kind::Picture, &image.id, true),
                // A drawing covers with its own shape, which is not a box.
                HeadingContent::Drawing(_) => (),
                HeadingContent::Text { lines: own, panel, .. } => {
                    if let Some(paint) = panel {
                        self.paint(e.bounds, map, paint);
                    }
                    lines[own.clone()].iter().for_each(|l| self.fixed(l, map));
                }
            }
        }
    }
}

/// The em of a line, from its baseline up. The rest of its box is leading.
pub(super) fn lettering(line: &PlacedLine) -> Option<Rect> {
    let r = line.advance_bounds();
    if line.text().trim().is_empty() || r.width <= 0. || r.height <= 0. {
        return None;
    }
    if line.line.writing.vertical() {
        return Some(r);
    }
    let size = line.line.runs.iter().map(|r| r.size).fold(0., f64::max);
    if size <= 0. { Some(r) } else { Some(Rect::new(r.x, line.baseline() - 0.8 * size, r.width, size)) }
}

/// The ink of a frame, in paint order. As in 1.x, a check between frames
/// reads a title with a design as the lines of its text, which are what
/// moves with the frame.
pub(super) fn frame(view: &Snapshot, page: &Page, frame: &ComposedFrame, to: Transform, designs: bool) -> Vec<Ink> {
    let mut pen = Pen { doc: view.document(), frame, to, out: vec![] };
    let map = frame.content_transform;
    let mirrored = page.flow_axes(&view.styles().page).0[0] < 0.;
    if let Some(panel) = &frame.panel {
        for s in panel.surfaces.iter() {
            pen.paint(s.bounds, frame.transform, &s.paint);
        }
        panel.label.iter().chain(panel.title.iter()).for_each(|l| pen.fixed(l, map));
    }
    for i in frame.fragments.clone() {
        let f = &page.fragments[i];
        if f.hidden {
            continue;
        }
        let map = f.transform;
        let title = page.heading_band(i).filter(|b| b.advanced);
        if let Some(band) = title.filter(|_| designs) {
            pen.design(&band.elements, &f.lines, map);
            continue;
        }
        if let Some(c) = &f.callout {
            pen.paint(c.backing, map, &c.paint);
            if let Some((r, paint)) = &c.stripe {
                pen.paint(*r, map, paint);
            }
            if let Some(tab) = &c.label {
                pen.fill(tab.bounds, map, tab.background);
                if let Some((r, color)) = tab.rule {
                    pen.fill(r, map, color);
                }
            }
            if let Some(art) = &c.art {
                pen.design(&art.elements, &art.lines, map);
            }
            f.positioned_lines().skip(f.lines.len()).for_each(|l| pen.fixed(l, map));
        }
        match f.object.as_deref() {
            Some(Object::Image(image)) => pen.picture(image, map),
            Some(Object::Comic(c)) => pen.add(c.sheet().frame, map, Kind::Picture, "", true),
            Some(Object::Table(t)) => pen.add(t.bounds, map, Kind::Fixed, f.anchor.as_deref().unwrap_or(""), false),
            Some(Object::Vector { bounds, .. }) => pen.add(*bounds, map, Kind::Line, "", true),
            None => (),
        }
        for l in title.map_or(&f.lines, |band| &band.ordinary).iter() {
            let kind = match l.role {
                // The boxes of an initial and of a marker carry leading that
                // reaches past the lines beside them.
                LineRole::Cell(..)
                | LineRole::Initial
                | LineRole::Hanging
                | LineRole::Marker
                | LineRole::Annotation => continue,
                LineRole::Caption | LineRole::ResourceNote => Kind::Fixed,
                _ => Kind::Line,
            };
            // The check of 1.x reads a line from the start of its measure,
            // however it is aligned there.
            let mut r = l.bounds;
            if mirrored && (l.line.rtl || l.role == LineRole::Body) {
                r.x += l.line.measure - l.line.natural;
            }
            if !l.text().trim().is_empty() && r.width > 0. && r.height > 0. {
                pen.add(r, map, kind, l.text(), true);
            }
        }
    }
    frame.marks.iter().for_each(|l| pen.fixed(l, map));
    pen.out
}

/// Area of the union of a few boxes, by a sweep over their edges.
pub(super) fn area(boxes: &[Rect]) -> f64 {
    if let [r] = boxes {
        return r.width * r.height;
    }
    let mut edges: Vec<f64> = boxes.iter().flat_map(|r| [r.x, r.right()]).collect();
    edges.sort_unstable_by(f64::total_cmp);
    edges.dedup();
    let mut total = 0.;
    for pair in edges.windows(2) {
        let over = boxes.iter().filter(|r| r.x <= pair[0] && r.right() >= pair[1]);
        let mut spans: Vec<_> = over.map(|r| (r.y, r.bottom())).collect();
        spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut reached = f64::NEG_INFINITY;
        let mut depth = 0.;
        for (top, bottom) in spans {
            depth += (bottom - top.max(reached)).max(0.);
            reached = reached.max(bottom);
        }
        total += depth * (pair[1] - pair[0]);
    }
    total
}

/// The pieces of `ink` under each of `covers`, if they are deeper than
/// `depth` both ways. Boxes that only touch hide nothing.
pub(super) fn cuts<'a>(ink: &Ink, covers: impl IntoIterator<Item = &'a Ink>, depth: f64) -> Vec<(Rect, &'a Ink)> {
    let mut out = vec![];
    for c in covers {
        // Words over a picture are a matter of contrast.
        if ink.kind == Kind::Picture && c.kind.text() {
            continue;
        }
        let deep = |r: &Rect| r.width >= depth && r.height >= depth;
        let Some(cut) = ink.bounds.intersection(c.bounds).filter(deep) else { continue };
        let Some(shape) = &c.shape else {
            out.push((cut, c));
            continue;
        };
        let pieces: Vec<Rect> = shape.iter().filter_map(|r| ink.bounds.intersection(*r)).collect();
        if pieces.iter().copied().reduce(Rect::union).is_some_and(|r| deep(&r)) {
            out.extend(pieces.into_iter().map(|r| (r, c)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_of_a_union_counts_every_point_once() {
        let r = Rect::new;
        assert_eq!(area(&[]), 0.);
        assert_eq!(area(&[r(0., 0., 2., 3.)]), 6.);
        assert_eq!(area(&[r(0., 0., 2., 2.), r(1., 1., 2., 2.)]), 7.);
        assert_eq!(area(&[r(0., 0., 4., 4.), r(1., 1., 1., 1.), r(0., 5., 4., 1.)]), 20.);
    }
}
