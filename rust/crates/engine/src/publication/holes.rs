//! What a die-cut page looks like once cut: the paper that is left, and the
//! pages below that show in its holes.
use crate::{Color, DieHole, PathElement, Rect, Snapshot, Styles, color::Cmyk, style::dim, vdt::die};
use std::sync::Arc;

/// The board after the last leaf.
pub(super) const BOARD: Color = Color::rgb(0x3b, 0x38, 0x33);

/// Strokes along the edge of a hole, kept inside of it: a shadow on the page
/// below, darker towards the edge, and the side of the paper.
pub(super) const EDGE: [(Color, f64); 6] = [
    (Color { r: 0, g: 0, b: 0, a: 10 }, 20.),
    (Color { r: 0, g: 0, b: 0, a: 15 }, 16.),
    (Color { r: 0, g: 0, b: 0, a: 20 }, 12.),
    (Color { r: 0, g: 0, b: 0, a: 25 }, 8.),
    (Color { r: 0, g: 0, b: 0, a: 25 }, 4.),
    (Color { r: 0, g: 0, b: 0, a: 82 }, 1.5),
];

/// A page seen through all the holes above it.
pub(super) struct Layer {
    /// None for the board.
    pub page: Option<usize>,
    /// The holes of each page above, from the nearest one. It shows where
    /// each of them has one.
    pub above: Vec<Vec<DieHole>>,
}

pub(super) fn of(view: &Snapshot, page: usize) -> &[DieHole] {
    view.page(page).and_then(|p| p.die_cut.as_ref()).map_or(&[], |cut| &cut.holes)
}

pub(super) fn outline(view: &Snapshot, page: usize) -> Option<&Arc<[PathElement]>> {
    view.page(page)?.die_cut.as_ref()?.outline.as_ref()
}

/// The pages that show in a page, from the nearest one. Boxes tell where the
/// holes of two leaves meet, so a deep tunnel stays cheap.
pub(super) fn below(view: &Snapshot, page: usize) -> Vec<Layer> {
    let mut found = vec![];
    let mut above = vec![];
    let mut at = Some(page);
    let mut open: Option<Rect> = None;
    while let Some(n) = at {
        let mut region: Option<Rect> = None;
        let mut here = vec![];
        for hole in of(view, n) {
            let seen = match open {
                None => Some(hole.bounds),
                Some(open) => hole.bounds.intersection(open),
            };
            if let Some(seen) = seen {
                region = Some(region.map_or(seen, |r| r.union(seen)));
                here.push(hole.clone());
            }
        }
        if here.is_empty() {
            break;
        }
        open = region;
        above.push(here);
        at = die::beneath(n, view.styles().page.recto(n), view.page_count());
        found.push(Layer { page: at, above: above.clone() });
    }
    found
}

/// How `print.dieLine` draws what a die cuts.
pub(super) struct DieLine {
    pub printed: bool,
    pub ink: String,
    pub cmyk: Cmyk,
    /// In points.
    pub width: f64,
}

impl DieLine {
    pub fn read(styles: &Styles) -> Self {
        let v = &styles.settings["print"]["dieLine"];
        let dpi = styles.page.dpi;
        let own = &v["cmyk"];
        let channel = |k| own[k].as_f64().unwrap_or(0.).clamp(0., 100.) / 100.;
        Self {
            printed: v["output"] != "none",
            ink: v["ink"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Die").to_owned(),
            cmyk: if own.is_object() { ["c", "m", "y", "k"].map(channel) } else { [0., 1., 0., 0.] },
            width: dim(&v["width"], dpi, 0., 0.25 * dpi / 72.) * 72. / dpi,
        }
    }
}
