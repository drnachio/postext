//! Pure geometry of a page design. Local design coordinates refer to
//! the already mirrored page area. Logical start is on its left.
use super::{Template, array, references::anchor};
use crate::{Point, Rect, style::pixels};
use serde_json::Value;

/// Page rectangles and measurement units for a particular instance.
/// All input and output coordinates are in document pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Areas {
    /// Default container according to the template's `area`.
    pub area: Rect,
    /// Trim box.
    pub page: Rect,
    /// Outer box including bleed.
    pub bleed: Rect,
    /// Resolution for absolute measurements.
    pub dpi: f64,
    /// Body font size used for relative lengths.
    pub em: f64,
}

/// Reusable working storage for design previews. Contents are reset
/// before each pass. Use one buffer per concurrent placement request.
#[derive(Debug, Default)]
pub struct FrameBuffer {
    placed: Vec<Option<Rect>>,
}

/// Unrotated, pre-fit box for a named frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameRect<'a> {
    /// Index in [Template::frames].
    pub index: usize,
    /// Frame name in this design.
    pub name: &'a str,
    /// Page coordinates before rotation.
    pub rect: Rect,
}

#[derive(Clone, Copy, Default)]
pub(crate) enum Pin {
    #[default]
    Start,
    Middle,
    End,
}
impl Pin {
    pub(crate) fn room(self, coordinate: f64, lo: f64, hi: f64) -> f64 {
        match self {
            Self::Start => hi - coordinate,
            Self::Middle => 2. * (coordinate - lo).min(hi - coordinate),
            Self::End => coordinate - lo,
        }
        .max(0.)
    }
    pub(crate) fn shift(self, size: f64) -> f64 {
        match self {
            Self::Start => 0.,
            Self::Middle => 0.5 * size,
            Self::End => size,
        }
    }
}
pub(crate) fn pins(edge: &str, r: Rect, element: bool) -> (Point, Pin, Pin) {
    use Pin::{End, Middle, Start};
    let (x, y, px, py) = match edge {
        "top" => (r.center().x, r.y, Middle, Start),
        "top-end" | "top-right" => (r.right(), r.y, End, Start),
        "left" | "start" => (r.x, r.center().y, Start, Middle),
        "center" => (r.center().x, r.center().y, Middle, Middle),
        "right" | "end" => (r.right(), r.center().y, End, Middle),
        "bottom-left" | "bottom-start" => (r.x, r.bottom(), Start, End),
        "bottom" => (r.center().x, r.bottom(), Middle, End),
        "bottom-right" | "bottom-end" => (r.right(), r.bottom(), End, End),
        "right-of" if element => (r.right(), r.y, Start, Start),
        "left-of" if element => (r.x, r.y, End, Start),
        "below" if element => (r.x, r.bottom(), Start, Start),
        "above" if element => (r.x, r.y, Start, End),
        "align-bottom" if element => (r.x, r.bottom(), Start, End),
        "align-right" | "align-end" if element => (r.right(), r.y, End, Start),
        _ => (r.x, r.y, Start, Start),
    };
    (Point::new(x, y), px, py)
}

impl Areas {
    fn px(&self, v: &Value) -> Option<f64> {
        v.is_object().then(|| pixels(v, self.dpi, self.em).ok()).flatten()
    }
    fn fixed(&self, v: &Value, total: f64) -> Option<f64> {
        if let Some(percent) = v["percent"].as_f64() {
            return Some(total * percent / 100.);
        }
        self.px(v)
    }
    fn cell(&self, grid: &Value, cell: &Value) -> Rect {
        let gap = |key: &str| self.px(&grid[key]).unwrap_or_default();
        let col_gap = gap("columnGap");
        let row_gap = gap("rowGap");
        let cols = grid["columns"].as_f64().unwrap_or(1.);
        let rows = grid["rows"].as_f64().unwrap_or(1.);
        let w = (self.area.width - (cols - 1.) * col_gap) / cols;
        let h = (self.area.height - (rows - 1.) * row_gap) / rows;
        let n = |key: &str| cell[key].as_f64().unwrap_or(1.);
        Rect::new(
            self.area.x + (n("col") - 1.) * (w + col_gap),
            self.area.y + (n("row") - 1.) * (h + row_gap),
            n("cols") * w + (n("cols") - 1.) * col_gap,
            n("rows") * h + (n("rows") - 1.) * row_gap,
        )
    }

    /// The caller resolves the reference box before measuring natural
    /// size. This avoids reentrant measurement during graph traversal.
    pub(crate) fn place(
        &self,
        item: &Value,
        grid: &Value,
        reference: Option<Rect>,
        natural_width: Option<&mut dyn FnMut(f64) -> f64>,
        natural: impl FnOnce(f64) -> f64,
    ) -> Rect {
        self.member(item, grid, reference, natural_width, natural, (&item["placement"], false))
    }

    // A continuation may inherit its lead's anchor or release a frame.
    // Keep the template and its source-addressed configuration immutable.
    pub(crate) fn member(
        &self,
        item: &Value,
        grid: &Value,
        reference: Option<Rect>,
        natural_width: Option<&mut dyn FnMut(f64) -> f64>,
        natural: impl FnOnce(f64) -> f64,
        (placement, collapsed): (&Value, bool),
    ) -> Rect {
        let group = item["kind"].is_string();
        let size = if group { &placement["size"] } else { item };
        let hw = &size["height"];
        let fixed_width = self.fixed(&size["width"], self.area.width);
        let fixed_height = self.fixed(hw, self.area.height);
        let limit = |value: f64, min: &str, max: &str| {
            value.min(self.px(&item[max]).unwrap_or(f64::INFINITY)).max(self.px(&item[min]).unwrap_or(0.)).max(0.)
        };
        let cell = item["grid"].is_object() && grid.is_object();
        let (point, px, py, room_x, room_y) = if cell {
            let r = self.cell(grid, &item["grid"]);
            (r.origin(), Pin::Start, Pin::Start, r.width, r.height)
        } else if !placement.is_object() {
            (self.area.origin(), Pin::Start, Pin::Start, self.area.width, self.area.height)
        } else {
            let edge = &placement["anchor"];
            let container = match edge["to"].as_str() {
                Some("page") => self.page,
                Some("bleed") => self.bleed,
                _ => self.area,
            };
            let (mut point, px, py) =
                pins(edge["edge"].as_str().unwrap_or_default(), reference.unwrap_or(container), reference.is_some());
            point.x += self.px(&placement["offset"]["x"]).unwrap_or(0.);
            point.y += self.px(&placement["offset"]["y"]).unwrap_or(0.);
            let room_x = px.room(point.x, container.x, container.right());
            let room_y = py.room(point.y, container.y, container.bottom());
            (point, px, py, room_x, room_y)
        };
        let width = if size["width"] == "auto"
            && let Some(f) = natural_width
        {
            let max = if cell { room_x } else { self.px(&item["maxWidth"]).unwrap_or(room_x).min(room_x) };
            f(max).min(room_x)
        } else {
            fixed_width.unwrap_or(room_x)
        };
        let width = limit(width, "minWidth", "maxWidth");
        let use_cell = cell && item["fieldPaths"].get("height").is_none() && placement["size"].get("height").is_none();
        let height = if use_cell {
            room_y
        } else if let Some(h) = fixed_height {
            h
        } else if hw == "auto" && !group {
            let h = natural(width);
            if cell { h } else { h.min(room_y) }
        } else {
            room_y
        };
        let height = if collapsed { 0. } else { limit(height, "minHeight", "maxHeight") };
        Rect::new(point.x - px.shift(width), point.y - py.shift(height), width, height)
    }
}

impl Template {
    pub(crate) fn reference(&self, areas: Areas, placed: &[Option<Rect>], item: &Value) -> Option<Rect> {
        let mut next = anchor(item);
        let mut dependency = None;
        let mut stack = vec![];
        while let Some(key) = next {
            if let Some(&j) = self.frames.get(key)
                && let Some(r) = placed[j]
            {
                dependency = Some(r);
                break;
            }
            let Some(group) = self.group(key) else {
                break;
            };
            if stack.len() >= self.groups().len() {
                break;
            }
            if !group["grid"].is_object() && !group["placement"].is_object() {
                dependency = array(&group["frames"])
                    .iter()
                    .filter_map(|s| placed[*self.frames.get(s.as_str()?)?])
                    .reduce(Rect::union);
                break;
            }
            stack.push(group);
            next = anchor(group);
        }
        for g in stack.into_iter().rev() {
            dependency = Some(areas.place(g, &self.data["grid"], dependency, None, |_| 0.));
        }
        dependency
    }
    /// Design preview in dependency order. Unmeasured automatic heights
    /// use one fifth of the template area, capped at the available depth.
    /// Use the VDT instead to inspect final content-dependent geometry.
    pub fn rectangles(&self, areas: Areas) -> Vec<FrameRect<'_>> {
        self.rectangles_with(areas, |_, _| areas.area.height / 5.)
    }
    /// Resolve design rectangles with application-provided content
    /// heights. The callback takes the frame index and available width.
    pub fn rectangles_with(&self, areas: Areas, measure: impl FnMut(usize, f64) -> f64) -> Vec<FrameRect<'_>> {
        let mut result = Vec::with_capacity(self.frames().len());
        self.visit_rectangles(areas, &mut FrameBuffer::default(), measure, |f| result.push(f));
        result
    }

    /// Visit each preview box in dependency order, reusing working memory
    /// across requests. The callback receives the same values as
    /// [Self::rectangles_with]. Neither callback needs to allocate.
    pub fn visit_rectangles<'a>(
        &'a self,
        areas: Areas,
        buffer: &mut FrameBuffer,
        mut measure: impl FnMut(usize, f64) -> f64,
        mut visit: impl FnMut(FrameRect<'a>),
    ) {
        buffer.placed.clear();
        buffer.placed.resize(self.frames().len(), None);
        for &index in self.frame_order() {
            let f = &self.frames()[index];
            let reference = self.reference(areas, &buffer.placed, f);
            let rect = areas.place(f, &self.data["grid"], reference, None, |w| measure(index, w));
            buffer.placed[index] = Some(rect);
            visit(FrameRect { index, name: f["name"].as_str().unwrap_or_default(), rect });
        }
    }
}
