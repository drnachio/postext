//! Resolve a panel tree in a page, strip or uncut two-page frame.
use super::polygon::{HalfPlane, clip_segment, corners};
use super::{Axis, MIN_PERCENT, SplitList, point_in_polygon, polygon_bounds};
use crate::{Error, Point, Rect, Result};

/// The page's visual reading direction. Panel zero still comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// Columns begin at the left.
    #[default]
    Ltr,
    /// Columns begin at the right.
    Rtl,
}

/// A physical frame edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// Minimum y.
    Top,
    /// Maximum y.
    Bottom,
    /// Minimum x.
    Left,
    /// Maximum x.
    Right,
}
impl Direction {
    /// Resolve a physical or logical edge name in this direction.
    pub fn edge(self, name: &str) -> Option<Edge> {
        match name {
            "top" => Some(Edge::Top),
            "bottom" => Some(Edge::Bottom),
            "left" => Some(Edge::Left),
            "right" => Some(Edge::Right),
            "start" => Some(if self == Self::Ltr { Edge::Left } else { Edge::Right }),
            "end" => Some(if self == Self::Ltr { Edge::Right } else { Edge::Left }),
            _ => None,
        }
    }
}

/// A compact set of physical edges used for touching sides and bleed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges(u8);
impl Edges {
    /// Bleed is allowed at any side a panel actually reaches.
    pub const ALL: Self = Self(15);
    /// No selected edges.
    pub const NONE: Self = Self(0);
    /// Check one edge.
    pub fn contains(self, side: Edge) -> bool {
        self.0 & (1 << (side as u8)) != 0
    }
    /// Pinned order for exchange and deterministic iteration.
    pub fn iter(self) -> impl Iterator<Item = Edge> {
        [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right].into_iter().filter(move |&e| self.contains(e))
    }
}
impl FromIterator<Edge> for Edges {
    fn from_iter<I: IntoIterator<Item = Edge>>(items: I) -> Self {
        Self(items.into_iter().fold(0, |mask, e| mask | (1 << (e as u8))))
    }
}

/// One closed panel after gutters and any allowed bleed.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// Child indices in logical order.
    pub path: Vec<usize>,
    /// Convex polygon, without repeating the initial corner.
    pub polygon: Vec<Point>,
    /// Envelope of the final polygon.
    pub bounds: Rect,
    /// Whether all four edges are axis-aligned.
    pub rectangular: bool,
    /// Sides touched by at least two vertices before bleed.
    pub touches: Edges,
    /// Envelope before gutter insets and bleed.
    pub raw: Rect,
}
impl Cell {
    /// Point on or inside a visible panel. An empty or collapsed
    /// panel cannot capture clicks.
    pub fn contains(&self, p: Point) -> bool {
        self.polygon.len() >= 3
            && self.bounds.width > 0.
            && self.bounds.height > 0.
            && self.bounds.contains(p)
            && point_in_polygon(&self.polygon, p)
    }
}

/// A physical handle and its limits for a parallel drag.
#[derive(Clone, Debug, PartialEq)]
pub struct Divider {
    /// Path to the parent group.
    pub path: Vec<usize>,
    /// Index of the cell before the line.
    pub boundary: usize,
    /// Direction of the parent list.
    pub axis: Axis,
    /// Segment clipped to all ancestors.
    pub segment: [Point; 2],
    /// Constant physical distance between adjacent panels.
    pub gutter: f64,
    /// Parent envelope without gutters.
    pub parent: Rect,
    /// Logical percentages at the start and end.
    pub percentages: [f64; 2],
    /// Minimum and maximum start percent for a parallel drag.
    pub limits: [f64; 2],
}

/// Frame dimensions and writing direction, in layout pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// Frame of the whole comic.
    pub frame: Rect,
    /// Outer boundary when bleed is enabled.
    pub bleed: Rect,
    /// Reading direction of the comic.
    pub direction: Direction,
    /// Separation between rows.
    pub row_gutter: f64,
    /// Separation between columns.
    pub column_gutter: f64,
}

/// Resolved cells and editable handles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    /// Leaves in logical order.
    pub cells: Vec<Cell>,
    /// Dividers in parent-first traversal order.
    pub lines: Vec<Divider>,
}
impl Geometry {
    /// First visible panel containing the point in frame coordinates.
    pub fn hit(&self, p: Point) -> Option<usize> {
        self.cells.iter().position(|c| c.contains(p))
    }
}

const EPS: f64 = 0.01;
fn touching(poly: &[Point], bounds: Rect) -> Edges {
    Edges::ALL
        .iter()
        .filter(|edge| {
            poly.iter()
                .filter(|p| match edge {
                    Edge::Top => (p.y - bounds.y).abs() < EPS,
                    Edge::Bottom => (p.y - bounds.y - bounds.height).abs() < EPS,
                    Edge::Left => (p.x - bounds.x).abs() < EPS,
                    Edge::Right => (p.x - bounds.x - bounds.width).abs() < EPS,
                })
                .nth(1)
                .is_some()
        })
        .collect()
}
fn rectangular(poly: &[Point], bounds: Rect) -> bool {
    poly.len() == 4
        && poly.iter().all(|p| {
            let x = p.x - bounds.x;
            let y = p.y - bounds.y;
            (x.abs() < EPS || (x - bounds.width).abs() < EPS) && (y.abs() < EPS || (y - bounds.height).abs() < EPS)
        })
}

struct Cut {
    start: Point,
    end: Point,
    normal: Point,
}
impl Cut {
    fn new(axis: Axis, r: Rect, dir: Direction, [s, e]: [f64; 2]) -> Self {
        let rtl = dir == Direction::Rtl;
        let x = |pct: f64| if rtl { r.right() - pct / 100. * r.width } else { r.x + pct / 100. * r.width };
        let (start, end) = if axis == Axis::Rows {
            (
                Point::new(if rtl { r.right() } else { r.x }, r.y + s / 100. * r.height),
                Point::new(if rtl { r.x } else { r.right() }, r.y + e / 100. * r.height),
            )
        } else {
            (Point::new(x(s), r.y), Point::new(x(e), r.bottom()))
        };
        let d = end - start;
        // Normalize before squaring. Keeping this operation order on
        // all targets avoids platform-specific hypot rounding in cuts.
        let scale = d.x.abs().max(d.y.abs());
        let len = if scale == 0. {
            1.
        } else {
            let ratio = d.x.abs().min(d.y.abs()) / scale;
            (1. + ratio * ratio).sqrt() * scale
        };
        let mut normal = Point::new(-d.y / len, d.x / len);
        let forward = if axis == Axis::Rows {
            normal.y
        } else if rtl {
            -normal.x
        } else {
            normal.x
        };
        if forward < 0. {
            normal = Point::new(-normal.x, -normal.y);
        }
        Self { start, end, normal }
    }
    fn side(&self, before: bool, inset: f64) -> HalfPlane {
        let n = self.normal;
        let limit = n.x * self.start.x + n.y * self.start.y;
        if before {
            HalfPlane { normal: n, limit: limit - inset }
        } else {
            HalfPlane { normal: Point::new(-n.x, -n.y), limit: -limit - inset }
        }
    }
}

impl Grid {
    /// Lay out all panels, asking once per leaf which edges may bleed.
    /// This operation has no font, host or graphics dependencies.
    pub fn layout(self, tree: &SplitList, bleed: impl FnMut(usize) -> Edges) -> Result<Geometry> {
        if !self.frame.is_valid()
            || !self.bleed.is_valid()
            || !self.row_gutter.is_finite()
            || !self.column_gutter.is_finite()
        {
            return Err(Error::Layout("invalid comic grid".into()));
        }
        let mut build =
            Builder { grid: self, bleed, path: vec![], planes: vec![], scratch: vec![], out: Geometry::default() };
        build.group(tree, &corners(self.frame), Axis::Rows)?;
        Ok(build.out)
    }
}

struct Builder<F> {
    grid: Grid,
    bleed: F,
    path: Vec<usize>,
    planes: Vec<HalfPlane>,
    scratch: Vec<Point>,
    out: Geometry,
}
impl<F: FnMut(usize) -> Edges> Builder<F> {
    fn group(&mut self, list: &SplitList, raw: &[Point], fallback: Axis) -> Result<()> {
        if self.path.len() > super::parse::MAX_NESTING {
            return Err(Error::Limit("comic split nesting"));
        }
        let axis = list.axis.unwrap_or(fallback);
        let parent = polygon_bounds(raw);
        let gutter = if axis == Axis::Rows { self.grid.row_gutter } else { self.grid.column_gutter };
        let lines = list.lines();
        let mut cuts = Vec::with_capacity(lines.len());
        for (i, &[a, b]) in lines.iter().enumerate() {
            let cut = Cut::new(axis, parent, self.grid.direction, [a, b]);
            let segment = clip_segment(raw, cut.start, cut.end);
            let [u, v] = if i == 0 { [0.; 2] } else { lines[i - 1] };
            let [x, y] = lines.get(i + 1).copied().unwrap_or([100.; 2]);
            let min = a.min(a + (u + MIN_PERCENT - a).max(v + MIN_PERCENT - b));
            let max = a.max(a + (x - MIN_PERCENT - a).min(y - MIN_PERCENT - b));
            self.out.lines.push(Divider {
                path: self.path.clone(),
                boundary: i,
                axis,
                segment,
                gutter,
                parent,
                percentages: [a, b],
                limits: [min, max],
            });
            cuts.push(cut);
        }
        let mut child = Vec::with_capacity(raw.len() + 2);
        for (i, item) in list.items.iter().enumerate() {
            child.clear();
            child.extend_from_slice(raw);
            let depth = self.planes.len();
            for (cut, before) in [(i.checked_sub(1).and_then(|j| cuts.get(j)), false), (cuts.get(i), true)] {
                if let Some(cut) = cut {
                    cut.side(before, 0.).clip(&mut child, &mut self.scratch);
                    self.planes.push(cut.side(before, gutter / 2.));
                }
            }
            self.path.push(i);
            if let Some(group) = item.children.as_deref().filter(|g| !g.items.is_empty()) {
                self.group(group, &child, axis.cross())?;
            } else {
                self.leaf(&child);
            }
            self.path.pop();
            self.planes.truncate(depth);
        }
        Ok(())
    }

    fn leaf(&mut self, raw: &[Point]) {
        let frame = self.grid.frame;
        let outer = self.grid.bleed;
        let mut poly = corners(frame).to_vec();
        for plane in &self.planes {
            plane.clip(&mut poly, &mut self.scratch);
        }
        let touches = touching(&poly, frame);
        let allow = (self.bleed)(self.out.cells.len());
        let chosen = Edges(touches.0 & allow.0);
        if chosen != Edges::NONE {
            let top = if chosen.contains(Edge::Top) { outer.y } else { frame.y };
            let bottom = if chosen.contains(Edge::Bottom) { outer.bottom() } else { frame.bottom() };
            let left = if chosen.contains(Edge::Left) { outer.x } else { frame.x };
            let right = if chosen.contains(Edge::Right) { outer.right() } else { frame.right() };
            poly.clear();
            poly.extend_from_slice(&corners(Rect::new(left, top, right - left, bottom - top)));
            for plane in &self.planes {
                plane.clip(&mut poly, &mut self.scratch);
            }
        }
        let bounds = polygon_bounds(&poly);
        self.out.cells.push(Cell {
            path: self.path.clone(),
            bounds,
            rectangular: rectangular(&poly, bounds),
            polygon: poly,
            touches,
            raw: polygon_bounds(raw),
        });
    }
}
