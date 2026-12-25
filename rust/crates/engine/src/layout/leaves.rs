//! The paper of the book: the shapes that a die cuts through its leaves, and
//! the stock each page is printed on. Both sides of a leaf show the same
//! cut, so the other one has it mirrored across the sheet.
mod fences;
pub(super) use fences::Fences;

use crate::{
    PathElement, Rect, Styles, Transform,
    layout::design::contour,
    paint::{outline, parse_path_data},
    style::{array, dim},
    vdt::{DieCut, DieHole, Relief, ReliefPlate, die},
};
use serde_json::Value;
use std::sync::Arc;

/// Most pages that one range of a list expands to.
const RANGE: usize = 100_000;

/// A shape of `dieCuts.shapes`, or the box it is drawn in otherwise.
#[derive(Debug)]
pub(super) struct Shape<'a> {
    settings: &'a Value,
    pub leaves: usize,
    /// What text keeps from the hole, 0 for none.
    pub gap: f64,
}

/// A hole as it stands on the page where it was placed.
#[derive(Clone, Debug)]
pub(super) struct Die {
    pub id: Arc<str>,
    pub path: Arc<[PathElement]>,
    pub leaves: usize,
    pub gap: f64,
}

/// The cuts of a book.
#[derive(Debug)]
pub(super) struct Dice {
    shapes: Vec<Arc<Die>>,
    /// Ranges of pages and the shape placed on each.
    placed: Vec<(std::ops::RangeInclusive<usize>, usize)>,
    /// The leaf seen from its front and from its back.
    outline: [Option<Arc<[PathElement]>>; 2],
    /// Width of the sheet.
    width: f64,
}

fn boxed(v: &Value) -> bool {
    v["value"].is_number() && v["unit"].is_string()
}

fn view(v: &Value) -> [f64; 2] {
    match array(v) {
        [w, h] => match (w.as_f64(), h.as_f64()) {
            (Some(w), Some(h)) if w > 0. && h > 0. => [w, h],
            _ => [1.; 2],
        },
        _ => [1.; 2],
    }
}

/// Path data in the units of `viewBox`, stretched to a box. None when it
/// cannot be read or draws nothing.
pub(super) fn stretched(d: &Value, view_box: &Value, to: Rect) -> Option<Vec<PathElement>> {
    let path = parse_path_data(d.as_str()?.trim()).ok().filter(|p| !p.is_empty())?;
    let [w, h] = view(view_box);
    Some(outline::transformed(&path, Transform([to.width / w, 0., 0., to.height / h, to.x, to.y])))
}

fn length(v: &Value, styles: &Styles) -> f64 {
    dim(v, styles.page.dpi, 16., 0.)
}

/// The gap that `wrap` asks for. None when the text can run over the hole.
pub(super) fn gap(wrap: &Value, styles: &Styles) -> f64 {
    let otherwise = 3. / 25.4 * styles.page.dpi;
    if *wrap == false {
        0.
    } else if boxed(&wrap["gap"]) {
        length(&wrap["gap"], styles).max(0.)
    } else {
        otherwise
    }
}

pub(super) fn leaves(v: &Value) -> Option<usize> {
    v.as_f64().filter(|n| n.is_finite() && *n >= 1.).map(|n| n.min(1e6) as usize)
}

/// The shapes of the configuration that can be cut. The first one of an id
/// counts.
fn shapes(styles: &Styles) -> impl Iterator<Item = (&str, Shape<'_>)> {
    let mut seen = std::collections::BTreeSet::new();
    array(&styles.settings["dieCuts"]["shapes"]).iter().filter_map(move |s| {
        let id = s["id"].as_str().map(str::trim).filter(|id| !id.is_empty())?;
        let known = matches!(s["shape"].as_str(), Some("rect" | "roundRect" | "circle" | "ellipse"))
            || s["shape"] == "path" && s["d"].as_str().is_some_and(|d| !d.trim().is_empty());
        let placed = ["x", "y", "width", "height"].iter().all(|k| boxed(&s[*k]));
        (known && placed && seen.insert(id)).then(|| {
            (id, Shape { settings: s, leaves: leaves(&s["leaves"]).unwrap_or(1), gap: gap(&s["wrap"], styles) })
        })
    })
}

pub(super) fn shape<'a>(styles: &'a Styles, id: &str) -> Option<Shape<'a>> {
    shapes(styles).find(|(k, _)| *k == id).map(|(_, s)| s)
}

/// Whether a die of this id is cut.
pub(crate) fn defined(styles: &Styles, id: &str) -> bool {
    shape(styles, id.trim()).is_some()
}

impl Shape<'_> {
    /// Its outline in a box of the page. Path data that cannot be read cuts
    /// the whole box, so that the mistake is seen.
    pub fn within(&self, b: Rect, styles: &Styles) -> Vec<PathElement> {
        let s = self.settings;
        match s["shape"].as_str() {
            Some("roundRect") => {
                let r = &s["radius"];
                let r = if boxed(r) { length(r, styles) } else { 3. / 25.4 * styles.page.dpi };
                outline::rounded_corners(b, [r; 4])
            }
            Some("circle") => {
                let d = b.width.min(b.height);
                outline::ellipse(Rect::new(b.x + (b.width - d) / 2., b.y + (b.height - d) / 2., d, d))
            }
            Some("ellipse") => outline::ellipse(b),
            Some("path") => stretched(&s["d"], &s["viewBox"], b).unwrap_or_else(|| outline::rectangle(b)),
            _ => outline::rectangle(b),
        }
    }

    fn own(&self, styles: &Styles) -> Vec<PathElement> {
        let px = |key: &str| length(&self.settings[key], styles);
        let trim = styles.page.trim_offset();
        self.within(Rect::new(trim + px("x"), trim + px("y"), px("width").max(0.), px("height").max(0.)), styles)
    }
}

/// Pages by their place in the book, counted from 1: `3-12`, `3,7,11-13`.
fn pages(list: &str) -> impl Iterator<Item = std::ops::RangeInclusive<usize>> + '_ {
    let number = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<usize>().ok()).flatten();
    list.split(',').filter_map(move |part| {
        let part = part.trim();
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (number(a.trim_end())?, number(b.trim_start())?),
            None => (number(part)?, number(part)?),
        };
        let (low, high) = (a.min(b), a.max(b));
        let high = high.min(low.saturating_add(RANGE));
        (high >= 1).then(|| low.max(1) - 1..=high - 1)
    })
}

fn mirrored(path: &[PathElement], width: f64) -> Vec<PathElement> {
    outline::transformed(path, Transform([-1., 0., 0., 1., width, 0.]))
}

/// What an element of a page template does to its leaf.
pub(super) enum Work {
    Hole(Arc<Die>),
    Relief(ReliefPlate),
}

/// Whether the decoration of a template can cut the leaf of a page.
pub(super) fn templates(styles: &Styles) -> bool {
    let cuts = |e: &Value| e["kind"] == "cut" && relief(e).is_none();
    let own = |t: &Value| array(&t["decoration"]["elements"]).iter().any(cuts);
    array(&styles.settings["pageTemplates"]).iter().any(own)
}

fn relief(e: &Value) -> Option<Relief> {
    match e["process"].as_str() {
        Some("emboss") => Some(Relief::Emboss),
        Some("deboss") => Some(Relief::Deboss),
        _ => None,
    }
}

/// Read an element that cuts, set on a box of the page. A shape that does
/// not exist leaves the outline of the element.
pub(super) fn element(e: &Value, ordinal: usize, b: Rect, styles: &Styles) -> Work {
    let id = e["die"].as_str().map(str::trim).filter(|id| !id.is_empty());
    let named = id.and_then(|id| shape(styles, id));
    let path: Arc<[_]> = named.as_ref().map_or_else(|| contour(e, b), |s| s.within(b, styles)).into();
    if let Some(relief) = relief(e) {
        let source = e["id"].as_str().map_or_else(|| format!("cut-{}", ordinal + 1).into(), Arc::from);
        return Work::Relief(ReliefPlate { relief, path, source });
    }
    let (depth, room) = named.map_or_else(|| (1, gap(&Value::Null, styles)), |s| (s.leaves, s.gap));
    Work::Hole(Arc::new(Die {
        id: id.unwrap_or("#cut").into(),
        path,
        leaves: leaves(&e["leaves"]).unwrap_or(depth),
        gap: if e["wrap"].is_null() { room } else { gap(&e["wrap"], styles) },
    }))
}

impl Dice {
    /// None when no leaf of the book is cut, except by a template.
    pub fn read(styles: &Styles) -> Option<Self> {
        let settings = &styles.settings["dieCuts"];
        if !settings.is_object() {
            return None;
        }
        let width = styles.page.sheet().width;
        let shapes: Vec<_> = shapes(styles)
            .map(|(id, s)| Arc::new(Die { id: id.into(), path: s.own(styles).into(), leaves: s.leaves, gap: s.gap }))
            .collect();
        let named = |v: &Value| shapes.iter().position(|s| v.as_str().is_some_and(|id| id.trim() == &*s.id));
        let placed = array(&settings["pages"])
            .iter()
            .filter_map(|p| Some((p["pages"].as_str()?, named(&p["die"])?)))
            .flat_map(|(list, die)| pages(list).map(move |range| (range, die)))
            .collect();
        let front = whole_leaf(settings, styles);
        let back = front.as_ref().map(|p| mirrored(p, width).into());
        Some(Self { shapes, placed, outline: [front.map(Arc::from), back], width })
    }

    pub fn find(&self, id: &str) -> Option<&Arc<Die>> {
        self.shapes.iter().find(|s| &*s.id == id)
    }

    /// The most leaves that one shape goes through.
    pub fn reach(&self) -> usize {
        self.shapes.iter().map(|s| s.leaves).max().unwrap_or(1)
    }

    pub fn on_pages(&self) -> bool {
        !self.placed.is_empty()
    }

    /// Whether a hole can meet the text.
    pub fn wraps(&self) -> bool {
        self.shapes.iter().any(|s| s.gap > 0.)
    }

    /// The holes that the configuration cuts in a page, and those of `more`,
    /// each with the page it was placed on. Nothing is placed on a page past
    /// the end of the book. Pages count from the front of the whole book,
    /// also in one that goes on from another.
    pub fn holes(&self, page: usize, count: usize, more: impl Iterator<Item = (usize, Arc<Die>)>) -> Punch {
        let mut found = Punch::new(page, self.width);
        for (range, n) in &self.placed {
            let die = &self.shapes[*n];
            for at in found.reach(die).filter(|at| *at < count && range.contains(at)) {
                found.cut(at, die);
            }
        }
        more.for_each(|(at, die)| found.cut(at, &die));
        found
    }

    pub fn outline(&self, page: usize) -> Option<Arc<[PathElement]>> {
        self.outline[usize::from(!die::recto(page))].clone()
    }
}

/// The outline of a leaf seen from its front, unless it is the trimmed
/// page.
fn whole_leaf(settings: &Value, styles: &Styles) -> Option<Vec<PathElement>> {
    let trim = styles.page.trim();
    let own = &settings["outline"];
    if own["d"].as_str().is_some_and(|d| !d.trim().is_empty()) {
        return stretched(&own["d"], &own["viewBox"], trim);
    }
    let corners = &settings["corners"];
    let radius = length(&corners["radius"], styles);
    if !boxed(&corners["radius"]) || radius <= 0. {
        return None;
    }
    let fore = if styles.page.right_binding { [radius, 0., 0., radius] } else { [0., radius, radius, 0.] };
    let radii = if corners["edges"] == "all" { [radius; 4] } else { fore };
    Some(outline::rounded_corners(trim, radii))
}

/// The holes of one page.
pub(super) struct Punch {
    page: usize,
    width: f64,
    seen: Vec<(Arc<str>, Option<[i64; 4]>)>,
    pub holes: Vec<DieHole>,
}

fn spot(bounds: Option<Rect>) -> Option<[i64; 4]> {
    bounds.map(|b| [b.x, b.y, b.width, b.height].map(|v| (v + 0.5).floor() as i64))
}

impl Punch {
    pub fn new(page: usize, width: f64) -> Self {
        Self { page, width, seen: vec![], holes: vec![] }
    }

    /// Go on with the holes that a page has already.
    pub fn resume(page: usize, width: f64, cut: Option<&DieCut>) -> Self {
        let holes = cut.map_or(vec![], |c| c.holes.to_vec());
        let seen = holes.iter().map(|h| (h.die.clone(), spot(outline::hull(&h.path)))).collect();
        Self { page, width, seen, holes }
    }

    /// The pages where a die can be placed to go through this one.
    fn reach(&self, die: &Die) -> std::ops::RangeInclusive<usize> {
        let leaf = self.page / 2;
        leaf.saturating_sub(die.leaves.max(1) - 1) * 2..=leaf * 2 + 1
    }

    /// The hole of a die placed on page `at`. The same one is kept once.
    pub fn cut(&mut self, at: usize, d: &Die) {
        if !self.reach(d).contains(&at) {
            return;
        }
        let path =
            if die::recto(at) == die::recto(self.page) { d.path.clone() } else { mirrored(&d.path, self.width).into() };
        let bounds = outline::hull(&path);
        let key = spot(bounds);
        if self.seen.iter().any(|(id, k)| *id == d.id && *k == key) {
            return;
        }
        self.seen.push((d.id.clone(), key));
        let bounds = bounds.unwrap_or_default();
        self.holes.push(DieHole { die: d.id.clone(), path, bounds, clearance: d.gap });
    }

    /// What is cut in the leaf. None when it keeps its plain trim.
    pub fn finish(self, outline: Option<Arc<[PathElement]>>) -> Option<Arc<DieCut>> {
        (!self.holes.is_empty() || outline.is_some()).then(|| Arc::new(DieCut { holes: self.holes.into(), outline }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_of_pages_keep_their_order() {
        let read = |s: &str| pages(s).flatten().map(|n| n + 1).collect::<Vec<_>>();
        assert_eq!(read("5"), [5]);
        assert_eq!(read("3, 7 ,11 - 13"), [3, 7, 11, 12, 13]);
        assert_eq!(read("9-7,x,0,2-"), [7, 8, 9]);
        assert_eq!(read("0-2"), [1, 2]);
    }

    #[test]
    fn a_hole_goes_through_both_sides_of_its_leaves() {
        let path: Arc<[_]> = outline::rectangle(Rect::new(10., 20., 30., 40.)).into();
        let die = Die { id: "a".into(), path, leaves: 2, gap: 1. };
        let left = |page: usize, at: usize| {
            let mut punch = Punch::new(page, 100.);
            punch.cut(at, &die);
            punch.cut(at, &die);
            punch.holes.iter().map(|h| h.bounds.x).collect::<Vec<_>>()
        };
        assert!(left(1, 2).is_empty());
        assert_eq!(left(2, 2), [10.]);
        assert_eq!(left(3, 2), [60.]);
        assert_eq!(left(4, 2), [10.]);
        assert_eq!(left(5, 2), [60.]);
        assert!(left(6, 2).is_empty());
        // Placed on the back of a leaf, it goes through the front too.
        assert_eq!(left(2, 3), [60.]);
    }
}
