//! Adjacent panels, inset masks and the portion of the page a balloon
//! is allowed to visit. Only earlier placed ink constrains a later panel.
use super::super::{
    BodyKind,
    panel::{Balloon, Lettered},
    placement::{ForeignArt, ForeignBox, PanelArea},
};
use super::{SheetPlan, border, notes::Projected};
use crate::{
    Error, Point, Rect, Result,
    comics::{PanelBox, Writing, polygon::length},
};

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

fn tail(b: &Balloon) -> Option<[Point; 2]> {
    let tip = b.tail_tip?;
    let center = b.bounds.center();
    let delta = tip - center;
    let half = |n: f64| if n == 0. { 1. } else { n / 2. };
    let k = length(Point::new(delta.x / half(b.bounds.width), delta.y / half(b.bounds.height)));
    (k > 1.).then(|| [center + Point::new(delta.x / k, delta.y / k), tip])
}

fn sheet_area(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    Rect::new(x, y, (a.right().min(b.right()) - x).max(0.), (a.bottom().min(b.bottom()) - y).max(0.))
}

pub(super) struct Background<'a> {
    pub panel: &'a PanelBox,
    pub inset: bool,
    pub art: Projected,
}

fn above<'a>(all: &'a [Background<'_>], index: usize) -> impl Iterator<Item = &'a Vec<Point>> {
    let p = all[index].panel;
    all[index + 1..].iter().filter(move |q| q.inset && overlaps(p.bounds, q.panel.bounds)).map(|q| &q.panel.polygon)
}

impl SheetPlan<'_> {
    pub(super) fn area(
        &self,
        all: &[Background<'_>],
        index: usize,
        leaves: bool,
        done: &[Lettered],
    ) -> Result<PanelArea> {
        let current = &all[index];
        let p = current.panel;
        let frame = p.bounds;
        let reach = if leaves { frame.expand(frame.width.max(frame.height)) } else { frame };
        let mut area = PanelArea::new(p.index, p.polygon.clone());
        area.bounds = frame;
        area.inset = self.catalogue.inset();
        area.direction = self.sheet.direction;
        area.writing = if self.catalogue.vertical() { Writing::Vertical } else { Writing::Horizontal };
        area.locale = self.catalogue.locale().into();
        area.dpi = self.sheet.dpi;
        current.art.apply(&mut area);
        area.border = border(p);
        area.limit = Some(self.sheet.frame);
        area.trim = Some(self.trim);
        area.sheet = Some(sheet_area(self.bleed, self.trim.union(frame)));
        let destination = frame.expand(2. * area.inset);
        area.keep_out.extend(self.avoid.iter().copied().filter(|r| overlaps(*r, destination)));
        area.over.extend(above(all, index).cloned());
        // A public ForeignArt owns its polygons. Bound the total number
        // of points copied if many annotations share a complex clip.
        let mut left = 1_048_576usize;
        for (i, other) in all.iter().enumerate() {
            if i == index {
                continue;
            }
            let q = other.panel;
            area.neighbours.push(q.bounds);
            if !leaves {
                continue;
            }
            let mut masks = None;
            for (bounds, kind) in other.art.regions() {
                if !overlaps(bounds, q.bounds) || !overlaps(bounds, reach) {
                    continue;
                }
                let (under, size) = masks.get_or_insert_with(|| {
                    let under: Vec<_> = above(all, i).cloned().collect();
                    let size = q.polygon.len() + under.iter().map(Vec::len).sum::<usize>();
                    (under, size)
                });
                left = left.checked_sub(*size).ok_or(Error::Limit("foreign art clip points"))?;
                area.foreign_art.push(ForeignArt { bounds, kind, within: q.polygon.clone(), under: under.clone() });
            }
        }
        for b in done.iter().flat_map(Lettered::balloons).filter(|b| overlaps(b.bounds, reach)) {
            let round = b.role == crate::comics::Role::Speech
                && b.shape.is_some()
                && !matches!(b.style.outline.shape, BodyKind::Rectangle | BodyKind::Rounded | BodyKind::None);
            area.foreign.push(ForeignBox { bounds: b.bounds, round });
            area.foreign_tails.extend(tail(b));
        }
        Ok(area)
    }
}
