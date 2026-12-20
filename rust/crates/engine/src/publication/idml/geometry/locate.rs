//! Direct item lookup and coordinate conversions for an authored spread.
use super::super::{
    Document,
    spreads::{Item, Page, Spread},
};
use super::{Bounds, Components, Path, PathPoint, decompose, inverse, path_extent};
use crate::{Point, Transform};
use indexmap::IndexMap;
use serde::Serialize;

/// The inset text area in local and page coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TextBox {
    /// Local area after insets.
    pub inner: Bounds,
    /// Area mapped to the chosen page.
    #[serde(rename = "box")]
    pub bounds: Bounds,
}

/// Column relative to the inner text area.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    /// Distance from the content's left edge.
    pub left: f64,
    /// Usable width in points.
    pub width: f64,
}

/// The portion of an image shown through a frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GraphicCrop {
    /// Left offset as a fraction of picture width.
    pub x: f64,
    /// Top offset as a fraction of picture height.
    pub y: f64,
    /// Visible width fraction.
    pub width: f64,
    /// Visible height fraction.
    pub height: f64,
    /// Horizontal image scale.
    pub scale_x: f64,
    /// Vertical image scale.
    pub scale_y: f64,
    /// Clockwise rotation in degrees.
    pub rotation: f64,
    /// Placement reverses orientation.
    pub flipped: bool,
    /// Complete image bounds in the enclosing frame.
    pub picture: Bounds,
    /// Enclosing clipping frame.
    pub frame: Bounds,
}

/// Placement and ancestry of an object, borrowing its source.
#[derive(Clone, Debug)]
pub struct Located<'a> {
    /// Placed object.
    pub item: &'a Item,
    /// Owning regular spread or master.
    pub spread: &'a Spread,
    /// Enclosing objects, outermost first.
    pub parents: Vec<&'a Item>,
}
/// Resolved geometry in typographic points. References identify the
/// actual owner without cloning the contents of the page or spread.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemGeometry<'a> {
    /// Source spread.
    #[serde(skip)]
    pub spread: &'a Spread,
    /// Page with greatest intersection, absent on the pasteboard.
    #[serde(skip)]
    pub page: Option<&'a Page>,
    /// Document page, or negative one for the pasteboard and masters.
    pub page_index: isize,
    /// True for objects outside the pages of a spread.
    pub pasteboard: bool,
    /// Local coordinates to spread coordinates.
    pub to_spread: Transform,
    /// Local coordinates to the chosen page.
    pub to_page: Transform,
    /// Path points and handles in page coordinates.
    pub outline: Vec<Path>,
    /// Page-space box relative to the page origin.
    #[serde(rename = "box")]
    pub bounds: Bounds,
    /// Spread-space bounds including group content.
    pub spread_box: Bounds,
    /// Components of the object-to-spread transform.
    #[serde(flatten)]
    pub components: Components,
}

/// Reusable lookup by InDesign Self, preserving document, master and
/// nesting order. Rebuild after mutating the document.
#[derive(Debug)]
pub struct ItemIndex<'a> {
    doc: &'a Document,
    items: IndexMap<&'a str, Located<'a>>,
    templates: super::masters::MasterLookup<'a>,
}
impl<'a> ItemIndex<'a> {
    /// Index ordinary spreads before masters, visiting groups and states.
    pub fn new(doc: &'a Document) -> Self {
        let mut out = IndexMap::new();
        for spread in doc.layout.spreads.iter().chain(&doc.layout.master_spreads) {
            let mut pending: Vec<_> = spread.items.iter().rev().map(|s| (s, 0usize)).collect();
            let mut parents = Vec::new();
            while let Some((item, depth)) = pending.pop() {
                parents.truncate(depth);
                if !item.id.is_empty() {
                    out.entry(item.id.as_str()).or_insert_with(|| Located { item, spread, parents: parents.clone() });
                }
                parents.push(item);
                let children = item.children.iter().chain(item.states.iter().flatten().flat_map(|s| &s.items));
                pending.extend(children.rev().map(|c| (c, depth + 1)));
            }
        }
        Self { doc, templates: super::masters::MasterLookup::new(doc, &out), items: out }
    }
    /// Source of this placement index.
    pub fn document(&self) -> &'a Document {
        self.doc
    }
    /// Look up the first placed item with this identifier.
    pub fn get(&self, key: &str) -> Option<&Located<'a>> {
        self.items.get(key)
    }
    /// Look up an exact source object, including in the presence of duplicate IDs.
    pub fn locate(&self, item: &Item) -> Option<&Located<'a>> {
        self.get(&item.id).filter(|at| std::ptr::eq(at.item, item))
    }
    /// Visit placed items in source order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&'a str, &Located<'a>)> {
        self.items.iter().map(|(&id, at)| (id, at))
    }
    /// Resolve inherited top-level objects, from the deepest master
    /// forward. Explicit overrides and hidden parent chains are respected.
    pub fn master_items(&self, page: &Page) -> Vec<super::MasterItem<'a>> {
        self.templates.resolve(page)
    }
    /// Resolve a placed item by identifier.
    pub fn geometry(&self, id: &str) -> Option<ItemGeometry<'a>> {
        self.get(id)?.geometry()
    }
}
impl Document {
    /// Index the placements of items in this document.
    pub fn item_index(&self) -> ItemIndex<'_> {
        ItemIndex::new(self)
    }
}

impl Page {
    /// Page bounds in spread space.
    pub fn spread_box(&self) -> Bounds {
        self.bounds.transformed(self.transform)
    }
    /// Convert a point in the spread to a point relative to this page.
    pub fn page_matrix(&self) -> Transform {
        inverse(self.transform).then(Transform::translation(Point::new(-self.bounds.left, -self.bounds.top)))
    }
}
impl Spread {
    /// Select the page with the greatest positive intersection. Hairlines
    /// receive 0.01 points of tolerance. Ties keep the earlier page.
    pub fn page_under(&self, mut bounds: Bounds) -> Option<&Page> {
        if bounds.width() <= 0. || bounds.height() <= 0. {
            bounds.left -= 0.01;
            bounds.top -= 0.01;
            bounds.right += 0.01;
            bounds.bottom += 0.01;
        }
        let (mut best, mut area) = (None, 0.);
        for page in &self.pages {
            let overlap = bounds.overlap(page.spread_box());
            if overlap > area {
                area = overlap;
                best = Some(page)
            }
        }
        best
    }
}
impl Path {
    /// Map all anchors and both Bézier controls into another coordinate space.
    pub fn transformed(&self, m: Transform) -> Self {
        Self {
            open: self.open,
            points: self
                .points
                .iter()
                .map(|p| PathPoint { anchor: m.apply(p.anchor), left: m.apply(p.left), right: m.apply(p.right) })
                .collect(),
        }
    }
}
impl Item {
    /// Enclosing box after applying a transform, combining group children
    /// only when the parent has no path of its own.
    pub fn extent(&self, m: Transform) -> Option<Bounds> {
        if !self.paths.is_empty() {
            return path_extent(&self.paths, m);
        }
        let mut pending = Vec::new();
        pending.extend(self.children.iter().map(|c| (c, c.transform.then(m))));
        let mut bounds: Option<Bounds> = None;
        while let Some((child, t)) = pending.pop() {
            if child.paths.is_empty() {
                pending.extend(child.children.iter().map(|c| (c, c.transform.then(t))));
            } else if let Some(b) = path_extent(&child.paths, t) {
                bounds = Some(bounds.map_or(b, |v| v.union(b)))
            }
        }
        bounds
    }
    /// Inset box in object and page coordinates. Without a placement the
    /// two boxes are both local to this object.
    pub fn text_box(&self, geometry: Option<&ItemGeometry<'_>>) -> Option<TextBox> {
        let own = path_extent(&self.paths, Transform::IDENTITY)?;
        let [top, left, bottom, right] = self.text_frame.as_ref().map(|f| f.inset).unwrap_or_default();
        let top = own.top + top;
        let left = own.left + left;
        let inner = Bounds { left, top, right: left.max(own.right - right), bottom: top.max(own.bottom - bottom) };
        Some(TextBox { inner, bounds: geometry.map_or(inner, |g| inner.transformed(g.to_page)) })
    }
    /// Column widths and offsets in the inset text area. The iterator
    /// allocates no storage, even for an implausibly large source count.
    pub fn text_columns(&self) -> impl ExactSizeIterator<Item = Column> {
        let (count, gutter, width) = match (self.text_box(None), self.text_frame.as_ref()) {
            (Some(content), Some(frame)) => {
                let n = frame.columns.max(1);
                (n, frame.gutter, ((content.inner.width() - frame.gutter * (n - 1) as f64) / n as f64).max(0.))
            }
            _ => (0, 0., 0.),
        };
        (0..count).map(move |i| Column { left: i as f64 * (width + gutter), width })
    }
    /// Visible image window relative to the original placed image.
    pub fn graphic_crop(&self) -> Option<GraphicCrop> {
        let g = self.graphic.as_ref()?;
        let frame = path_extent(&self.paths, Transform::IDENTITY)?;
        let b = g.bounds;
        let (w, h) = (b.width(), b.height());
        if w <= 0. || h <= 0. {
            return None;
        }
        let seen = frame.transformed(inverse(g.transform));
        let (left, top) = (seen.left.max(b.left), seen.top.max(b.top));
        let (right, bottom) = (seen.right.min(b.right), seen.bottom.min(b.bottom));
        let d = decompose(g.transform);
        let mut crop = GraphicCrop {
            scale_x: d.scale_x,
            scale_y: d.scale_y,
            rotation: d.rotation,
            flipped: d.flipped,
            picture: b.transformed(g.transform),
            frame,
            ..Default::default()
        };
        if right > left && bottom > top {
            crop.x = (left - b.left) / w;
            crop.y = (top - b.top) / h;
            crop.width = (right - left) / w;
            crop.height = (bottom - top) / h;
        }
        Some(crop)
    }
}
impl<'a> Located<'a> {
    /// Full chain from the object's frame to the containing spread.
    pub fn spread_matrix(&self) -> Transform {
        let parents = self.parents.iter().fold(Transform::IDENTITY, |m, p| p.transform.then(m));
        self.item.transform.then(parents)
    }
    /// Resolve page, bounds, orientation and transformed path geometry.
    /// Empty objects and non-finite extents have no placement.
    pub fn geometry(&self) -> Option<ItemGeometry<'a>> {
        let mut result = self.placement()?;
        result.outline = self.item.paths.iter().map(|p| p.transformed(result.to_page)).collect();
        Some(result)
    }
    /// Return the placement without allocating a transformed outline.
    pub fn placement(&self) -> Option<ItemGeometry<'a>> {
        let to_spread = self.spread_matrix();
        let spread_box = self.item.extent(to_spread)?;
        if ![spread_box.left, spread_box.top, spread_box.right, spread_box.bottom].iter().all(|n| n.is_finite()) {
            return None;
        }
        let page = self.spread.page_under(spread_box);
        let from_spread = page.or_else(|| self.spread.pages.first()).map(Page::page_matrix).unwrap_or_default();
        let to_page = to_spread.then(from_spread);
        Some(ItemGeometry {
            spread: self.spread,
            page,
            page_index: page.map_or(-1, |p| p.index),
            pasteboard: page.is_none(),
            to_spread,
            to_page,
            outline: Vec::new(),
            bounds: spread_box.transformed(from_spread),
            spread_box,
            components: decompose(to_spread),
        })
    }
}
