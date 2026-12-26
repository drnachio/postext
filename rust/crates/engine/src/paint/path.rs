use crate::{Color, Error, FontId, FontLibrary, Point, Rect, Result, Typesetter};
use postext_shaping::{OutlineOutput, paint::*};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// One segment in a reusable path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathElement {
    /// Start a contour.
    Move(Point),
    /// Connect to the next point.
    Line(Point),
    /// Quadratic control point and endpoint.
    Quad(Point, Point),
    /// Cubic control points and endpoint.
    Cubic(Point, Point, Point),
    /// Return to the contour's first point.
    Close,
}

/// Borrowed path, with an allocation-free representation for rectangles
/// and rules. Glyph outlines use the font's y-up design coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Path<'a> {
    /// Axis-aligned box.
    Rect(Rect),
    /// Single straight segment.
    Rule(Point, Point),
    /// Arbitrary compound path.
    Contours(&'a [PathElement]),
}

impl crate::TaskMark {
    /// Share the exact outlines with backends that encode the square as text.
    pub(crate) fn paths(self) -> (Path<'static>, Option<Path<'static>>) {
        use PathElement::{Line, Move};
        const P: [Point; 3] = crate::TaskMark::TICK;
        const CHECK: [PathElement; 3] = [Move(P[0]), Line(P[1]), Line(P[2])];
        let outline = Rect::new(0., 0., 100., 100.).expand(-self.stroke(100.) / 2.);
        (Path::Rect(outline), self.checked.then_some(Path::Contours(&CHECK)))
    }
}

/// Whether a point inside multiple contours is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Winding {
    /// Use the signed winding number.
    #[default]
    NonZero,
    /// Use the parity of ray intersections.
    EvenOdd,
}

/// The appearance of a path. Stroke widths use the path's coordinate system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Brush {
    /// Solid interior.
    Fill(Color, Winding),
    /// Centered outline.
    Stroke(Color, f64),
    /// A centered stroke with round end caps and round joins.
    RoundStroke(Color, f64),
}

/// Decode a path in the existing OpenType paint stream, checking lengths
/// even for streams supplied by external consumers.
pub fn contours(cmds: &[u8], coordinates: &[f32]) -> Result<Vec<PathElement>> {
    let (pairs, remainder) = coordinates.as_chunks::<2>();
    let mut positions = pairs.iter();
    let mut point = || -> Result<Point> {
        let p = positions.next().ok_or_else(|| Error::InvalidFont("truncated path".into()))?;
        if !p[0].is_finite() || !p[1].is_finite() {
            return Err(Error::InvalidFont("non-finite path".into()));
        }
        Ok(Point::new(p[0].into(), p[1].into()))
    };
    let mut path = Vec::with_capacity(cmds.len());
    for &op in cmds {
        path.push(match op {
            PATH_MOVE => PathElement::Move(point()?),
            PATH_LINE => PathElement::Line(point()?),
            PATH_QUAD => PathElement::Quad(point()?, point()?),
            PATH_CUBIC => PathElement::Cubic(point()?, point()?, point()?),
            PATH_CLOSE => PathElement::Close,
            _ => return Err(Error::InvalidFont("unknown contour operation".into())),
        })
    }
    if positions.next().is_some() || !remainder.is_empty() {
        return Err(Error::InvalidFont("trailing path coordinates".into()));
    }
    Ok(path)
}

type Key = (FontId, u16);
/// Bounded, renderer-owned outline cache. A key belongs to a frozen set of
/// font instances, including their variation coordinates. Scale, position
/// and paint color do not change a design-unit outline.
pub struct GlyphCache {
    worker: Typesetter,
    paths: BTreeMap<Key, Arc<[PathElement]>>,
    order: VecDeque<Key>,
    scratch: OutlineOutput,
    bytes: usize,
    limit: usize,
}
// Store both curves in one allocation when the box uses both.
// Squared corners and invisible paint need no path storage.
type Corners = [PathElement; 10];

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum FramePaths {
    #[default]
    Square,
    Fill(Arc<Corners>),
    Stroke(Arc<Corners>),
    Both(Arc<[Corners; 2]>),
}

impl FramePaths {
    pub(crate) fn new(bounds: Rect, radius: f64, border: f64, fill: Color, stroke: Color) -> Self {
        if radius == 0. {
            return Self::Square;
        }
        let outer = if fill.a != 0 { rounded_elements(bounds, radius, 0.) } else { None };
        let inner = if stroke.a != 0 && border > 0. { rounded_elements(bounds, radius, border) } else { None };
        match (outer, inner) {
            (Some(a), Some(b)) => Self::Both(Arc::new([a, b])),
            (Some(a), _) => Self::Fill(Arc::new(a)),
            (_, Some(b)) => Self::Stroke(Arc::new(b)),
            _ => Self::Square,
        }
    }

    pub(crate) fn fill(&self, bounds: Rect) -> Path<'_> {
        match self {
            Self::Both(p) => Path::Contours(&p[0]),
            Self::Fill(p) => Path::Contours(&p[..]),
            _ => Path::Rect(bounds),
        }
    }

    pub(crate) fn stroke(&self, bounds: Rect, width: f64) -> Path<'_> {
        match self {
            Self::Both(p) => Path::Contours(&p[1]),
            Self::Stroke(p) => Path::Contours(&p[..]),
            _ => Path::Rect(bounds.expand(-width * 0.5)),
        }
    }
}

/// A rule along the lower edge of an inline box.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Rule {
    /// Open segments, to be stroked.
    Line(Arc<[PathElement]>),
    /// Round dots, to be filled.
    Dots(Arc<[PathElement]>),
}
impl Rule {
    /// Its pattern, as the styles name it.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Dots(_) => "dotted",
            Self::Line(path) if path.len() > 2 => "dashed",
            Self::Line(_) => "solid",
        }
    }
    /// `kind` is solid, dashed or dotted. A dot is one stroke wide.
    pub(crate) fn under(bounds: Rect, width: f64, kind: &str) -> Self {
        Self::across(bounds.x, bounds.right(), bounds.bottom() - width / 2., width, kind, 2.2)
    }
    /// The dots stand `pitch` strokes apart.
    pub(crate) fn across(left: f64, right: f64, y: f64, width: f64, kind: &str, pitch: f64) -> Self {
        use crate::{PathElement::*, Point};
        let step = width * if kind == "dotted" { pitch } else { 5. };
        let count = (((right - left) / step).ceil().max(1.) as usize).min(10_000);
        let from = |i: usize| left + i as f64 * step;
        match kind {
            "dotted" => {
                let mut out = Vec::with_capacity(count * 6);
                for i in 0..count {
                    circle(&mut out, Point::new(from(i), y), width / 2.);
                }
                Self::Dots(out.into())
            }
            "dashed" => Self::Line(
                (0..count)
                    .flat_map(|i| {
                        let end = (from(i) + 3. * width).min(right);
                        [Move(Point::new(from(i), y)), Line(Point::new(end, y))]
                    })
                    .collect(),
            ),
            _ => Self::Line([Move(Point::new(left, y)), Line(Point::new(right, y))].into()),
        }
    }
}

/// Add a closed circle to a path.
pub(crate) fn circle(out: &mut Vec<PathElement>, at: crate::Point, r: f64) {
    use crate::{PathElement::*, Point};
    let t = r * 0.5522847498307936;
    let p = |dx, dy| Point::new(at.x + dx, at.y + dy);
    out.extend([
        Move(p(r, 0.)),
        Cubic(p(r, t), p(t, r), p(0., r)),
        Cubic(p(-t, r), p(-r, t), p(-r, 0.)),
        Cubic(p(-r, -t), p(-t, -r), p(0., -r)),
        Cubic(p(t, -r), p(r, -t), p(r, 0.)),
        Close,
    ]);
}

pub(crate) fn rounded(box_: Rect, radius: f64, border: f64) -> Arc<[PathElement]> {
    rounded_elements(box_, radius, border).map(Arc::from).unwrap_or_default()
}

fn rounded_elements(box_: Rect, radius: f64, border: f64) -> Option<Corners> {
    use crate::{PathElement::*, Point};
    let x = border * 0.5;
    let r = (radius - x).max(0.);
    if r == 0. {
        return None;
    }
    let w = box_.width - x;
    let h = box_.height - x;
    let a = r * (1. - 0.5522847498307936);
    let p = |x, y| Point::new(x + box_.x, y + box_.y);
    Some([
        Move(p(x + r, x)),
        Line(p(w - r, x)),
        Cubic(p(w - a, x), p(w, x + a), p(w, x + r)),
        Line(p(w, h - r)),
        Cubic(p(w, h - a), p(w - a, h), p(w - r, h)),
        Line(p(x + r, h)),
        Cubic(p(x + a, h), p(x, h - a), p(x, h - r)),
        Line(p(x, x + r)),
        Cubic(p(x, x + a), p(x + a, x), p(x + r, x)),
        Close,
    ])
}
fn cost(path: &[PathElement]) -> usize {
    // Include a fixed charge for empty paths and the two index entries.
    std::mem::size_of_val(path).saturating_add(96)
}
impl GlyphCache {
    /// Start a cache with an explicit estimated byte budget. Zero disables
    /// retention but still allows callers to use transient paths.
    pub fn new(fonts: &FontLibrary, budget: usize) -> Self {
        Self {
            worker: Typesetter::new(fonts.clone()),
            paths: BTreeMap::new(),
            order: VecDeque::new(),
            scratch: OutlineOutput::default(),
            bytes: 0,
            limit: budget,
        }
    }
    /// Charged bytes of currently retained paths.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    /// Number of retained outlines.
    pub fn len(&self) -> usize {
        self.paths.len()
    }
    /// Whether there are any retained outlines.
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }
    /// Drop all retained geometry, including the shaper's temporary buffers.
    pub fn clear(&mut self) {
        self.paths.clear();
        self.order = VecDeque::new();
        self.worker.clear_cache();
        self.scratch = OutlineOutput::default();
        self.bytes = 0;
    }
    /// Shared geometry in font units. Empty outlines are normal for a space
    /// or for a face with a bitmap or layered glyph instead of an outline.
    pub fn outline(&mut self, face: FontId, glyph: u16) -> Result<Arc<[PathElement]>> {
        let key = (face, glyph);
        if let Some(path) = self.paths.get(&key) {
            return Ok(path.clone());
        }
        let slot = self.worker.slot(face)?;
        self.worker.registry.glyph_outline(slot.font_id, glyph, &mut self.scratch);
        let path: Arc<[PathElement]> = contours(&self.scratch.cmds, &self.scratch.coords)?.into();
        let size = cost(&path);
        if size <= self.limit {
            while self.bytes > self.limit - size {
                let Some(old) = self.order.pop_front() else { break };
                if let Some(value) = self.paths.remove(&old) {
                    self.bytes -= cost(&value)
                }
            }
            self.paths.insert(key, path.clone());
            self.order.push_back(key);
            self.bytes += size;
        }
        Ok(path)
    }
    /// Read the existing COLR, SVG, bitmap or outline paint program into
    /// caller-owned scratch storage. The packed format is shared with the
    /// Rust shaping crate and the existing web integration.
    pub fn color_glyph(
        &mut self,
        face: FontId,
        glyph: u16,
        palette: u16,
        foreground: Color,
        out: &mut PaintOutput,
    ) -> Result<usize> {
        let slot = self.worker.slot(face)?;
        let rgba = u32::from_be_bytes([foreground.r, foreground.g, foreground.b, foreground.a]);
        Ok(self.worker.registry.paint_glyph(slot.font_id, glyph, palette, rgba, out))
    }
}
