//! Physical panel frames and source associations.
use super::{BorderStyle, Direction, Divider, Leaf, PlacedPicture};
use crate::{Point, Rect};
use std::{ops::Range, sync::Arc};

/// Physical panel in logical script order, including empty grid positions
/// and insets. Source ranges are local to the script in UTF-16.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelBox {
    /// Index among the generated frames of this sheet.
    pub index: usize,
    /// Corresponding source panel, if any.
    pub panel: Option<usize>,
    /// Original identifier, even when unsuitable for a frame name.
    pub id: Option<Arc<str>>,
    /// Effective frame name.
    pub name: Arc<str>,
    /// Stable exchange id for a frame within this chapter.
    pub frame_id: Arc<str>,
    /// Optional callout style identifier.
    pub box_style: Option<Arc<str>>,
    /// The complete panel instruction.
    pub source: Range<usize>,
    /// Whether this panel overlays a previous frame.
    pub inset: bool,
    /// Visible polygon with interior padding applied.
    pub polygon: Vec<Point>,
    /// Axis-aligned bounds of the polygon.
    pub bounds: Rect,
    /// Physical corner radius in layout pixels.
    pub radius: f64,
    /// Border width in pixels.
    pub border_width: f64,
    /// Border colour.
    pub border_color: Arc<str>,
    /// Physical edge treatment.
    pub border_style: BorderStyle,
    /// Fill colour, absent for transparent panels.
    pub background: Option<Arc<str>>,
    /// Art clipped to the panel.
    pub art: Option<PlacedPicture>,
    /// Foreground layer that may cross the border.
    pub overlay: Option<PlacedPicture>,
    /// Effective authored alternative, falling back to the picture's description.
    pub alt: Option<Arc<str>>,
}

impl PanelBox {
    /// Default paint layer. Insets paint above ordinary frames.
    pub fn layer(&self) -> u8 {
        if self.inset { 2 } else { 1 }
    }
    /// A frame needs an explicit polygon in the interchange tree when
    /// its boundary cannot be described by a rectangle.
    pub fn needs_polygon(&self) -> bool {
        !super::grid::rectangular(&self.polygon, self.bounds)
    }
    /// Whether this point is inside a nonempty panel polygon.
    pub fn contains(&self, p: Point) -> bool {
        super::polygon::contains(&self.polygon, self.bounds, p)
    }
    /// Balloon identifier for the item's order inside this panel.
    pub fn balloon_id(&self, order: usize) -> String {
        format!("{}:b{}", self.frame_id, order)
    }
}

/// Protected image that could not fill its panel without clipping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letterbox {
    /// Image resource.
    pub resource: Arc<str>,
    /// Generated panel index.
    pub panel: usize,
    /// Fence-local range through the panel header, in UTF-16.
    pub source: Range<usize>,
}

/// Physical grid, frames and artwork of a page, strip or uncut spread.
/// All positions are in layout pixels. Lettering is a separate operation.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// Ordinal among the chapter's comic fences.
    pub fence: usize,
    /// Resolved physical frame.
    pub frame: Rect,
    /// Effective writing direction of the grid.
    pub direction: Direction,
    /// Which physical half of a spread this page represents, if any.
    pub side: Option<super::Side>,
    /// Optional fitted page in a viewer.
    pub leaf: Option<Leaf>,
    /// Effective pixels per inch.
    pub dpi: f64,
    /// Extent of the source fence in UTF-16.
    pub length: usize,
    /// Split value range or the insertion point of an inferred split.
    pub split: Range<usize>,
    /// Panels and inset frames in logical order.
    pub panels: Vec<PanelBox>,
    /// Physical split handles in pre-order.
    pub dividers: Vec<Divider>,
    /// Protected-area warnings in panel order.
    pub warnings: Vec<Letterbox>,
}
impl Sheet {
    /// Chapter-local exchange identifier.
    pub fn id(&self) -> String {
        format!("cm{}", self.fence)
    }
    /// Topmost panel at the point, respecting inset layers and cell clipping.
    pub fn hit(&self, p: Point) -> Option<&PanelBox> {
        self.panels.iter().filter(|v| v.contains(p)).max_by_key(|v| v.layer())
    }
    /// Find a frame by its chapter-local exchange identifier.
    pub fn frame_by_id(&self, id: &str) -> Option<&PanelBox> {
        self.panels.iter().find(|p| &*p.frame_id == id)
    }
}

impl PanelBox {
    pub(super) fn translate(&mut self, by: Point) {
        self.bounds = self.bounds.translate(by);
        for p in &mut self.polygon {
            *p = *p + by;
        }
        for picture in self.art.iter_mut().chain(&mut self.overlay) {
            let b = &mut picture.placement.bounds;
            *b = b.translate(by);
        }
    }
}

impl Divider {
    pub(super) fn translate(&mut self, by: Point) {
        self.parent = self.parent.translate(by);
        for p in &mut self.segment {
            *p = *p + by;
        }
    }
}

impl Sheet {
    /// Move the composition in sheet coordinates. Original image fractions,
    /// the viewer leaf and source positions are independent of this move.
    pub fn translate(&mut self, by: Point) {
        self.frame = self.frame.translate(by);
        for panel in &mut self.panels {
            panel.translate(by);
        }
        for divider in &mut self.dividers {
            divider.translate(by);
        }
    }

    /// Place a local strip into a flow slot. The flow transform determines
    /// the slot's origin on paper. The strip already has its physical axes.
    pub fn placed(mut self, slot: Rect, flow_to_page: crate::Transform) -> Self {
        self.translate(flow_to_page.bounds(slot).origin());
        self
    }
}
impl PanelBox {
    pub(crate) fn authored_alt(&self) -> Option<&Arc<str>> {
        let alt = match (&self.alt, &self.art, &self.overlay) {
            (Some(alt), _, _) => Some(alt),
            (None, None, Some(pop)) => pop.picture.alt.as_ref(),
            _ => None,
        };
        alt.filter(|s| !s.trim().is_empty())
    }
    /// Verbal alternative for an illustration, falling back to the
    /// one-based panel label when the source has no description.
    pub fn alternative(&self) -> std::borrow::Cow<'_, str> {
        self.authored_alt()
            .map(|s| s.trim())
            .map_or_else(|| std::borrow::Cow::Owned(format!("Panel {}", self.index + 1)), std::borrow::Cow::Borrowed)
    }
}
