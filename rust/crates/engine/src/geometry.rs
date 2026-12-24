//! Device-independent geometry in document pixels. The origin is at the
//! top left. Positive x points right and positive y points down.

/// A location or displacement.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "publication", derive(serde::Serialize))]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

impl Point {
    /// Origin.
    pub const ZERO: Self = Self::new(0.0, 0.0);
    /// A location in the current coordinate space.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    /// Squared Euclidean distance.
    pub fn distance_squared(self, to: Self) -> f64 {
        (self.x - to.x).powi(2) + (self.y - to.y).powi(2)
    }
}
impl std::ops::Add for Point {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}
impl std::ops::Sub for Point {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

/// An axis-aligned rectangle with nonnegative extents.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "publication", derive(serde::Deserialize))]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width, in document units.
    pub width: f64,
    /// Height, in document units.
    pub height: f64,
}
impl Rect {
    /// Construct a rectangle from the top left and its dimensions.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }
    /// Top-left point.
    pub const fn origin(self) -> Point {
        Point::new(self.x, self.y)
    }
    /// Right edge.
    pub fn right(self) -> f64 {
        self.x + self.width
    }
    /// Bottom edge.
    pub fn bottom(self) -> f64 {
        self.y + self.height
    }
    /// Center point.
    pub fn center(self) -> Point {
        Point::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }
    /// Edges count as part of the rectangle.
    pub fn contains(self, point: Point) -> bool {
        self.x <= point.x && point.x <= self.right() && self.y <= point.y && point.y <= self.bottom()
    }
    /// Extents and position can be used by a drawing backend.
    pub fn is_valid(self) -> bool {
        self.width >= 0.0
            && self.height >= 0.0
            && [self.x, self.y, self.right(), self.bottom()].iter().all(|n| n.is_finite())
    }
    /// Positive area shared by the rectangles.
    pub fn intersection(self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let w = self.right().min(other.right()) - x;
        let h = self.bottom().min(other.bottom()) - y;
        (w > 0.0 && h > 0.0).then(|| Self::new(x, y, w, h))
    }
    /// True for a positive overlap.
    pub fn intersects(self, other: Self) -> bool {
        self.intersection(other).is_some()
    }
    /// Bounding box containing both rectangles.
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self::new(x, y, self.right().max(other.right()) - x, self.bottom().max(other.bottom()) - y)
    }
    /// Translate without changing the extents.
    pub fn translate(self, by: Point) -> Self {
        Self { x: self.x + by.x, y: self.y + by.y, ..self }
    }
    /// Conservative expansion in every direction.
    pub fn expand(self, by: f64) -> Self {
        Self::new(self.x - by, self.y - by, self.width + 2.0 * by, self.height + 2.0 * by)
    }
    /// Zero for a point inside, otherwise the squared distance to the nearest edge.
    pub fn distance_squared(self, point: Point) -> f64 {
        let dx = (self.x - point.x).max(point.x - self.right()).max(0.0);
        let dy = (self.y - point.y).max(point.y - self.bottom()).max(0.0);
        dx * dx + dy * dy
    }
}

/// A two-dimensional affine transform in standard `[a,b,c,d,e,f]` order.
/// The transformed x is a*x + c*y + e. The transformed y is b*x + d*y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "publication", derive(serde::Serialize))]
pub struct Transform(pub [f64; 6]);
impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}
impl Transform {
    /// Preserve all coordinates.
    pub const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    /// Apply a translation.
    pub const fn translation(p: Point) -> Self {
        Self([1.0, 0.0, 0.0, 1.0, p.x, p.y])
    }
    /// Independent horizontal and vertical scale.
    pub const fn scale(x: f64, y: f64) -> Self {
        Self([x, 0.0, 0.0, y, 0.0, 0.0])
    }
    /// Uniform scale about an origin that remains fixed.
    pub const fn scale_about(origin: Point, scale: f64) -> Self {
        Self([scale, 0., 0., scale, (1. - scale) * origin.x, (1. - scale) * origin.y])
    }
    /// Turn by an angle in radians, clockwise on the page, round a point.
    pub fn rotation(angle: f64, about: Point) -> Self {
        let (sin, cos) = angle.sin_cos();
        let x = about.x - about.x * cos + about.y * sin;
        Self([cos, sin, -sin, cos, x, about.y - about.x * sin - about.y * cos])
    }
    /// Apply this mapping and then the second mapping.
    pub fn then(self, next: Self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let [g, h, i, j, k, l] = next.0;
        Self([g * a + i * b, h * a + j * b, g * c + i * d, h * c + j * d, g * e + i * f + k, h * e + j * f + l])
    }
    /// Size of a unit after this mapping, one when it only moves and turns.
    pub fn factor(self) -> f64 {
        let [a, b, c, d, _, _] = self.0;
        if self.is_rigid() { 1. } else { (a * d - b * c).abs().sqrt() }
    }
    fn is_rigid(self) -> bool {
        let [a, b, c, d, _, _] = self.0;
        ((a * d - b * c).abs() - 1.).abs() < 1e-9
    }
    /// Map a point.
    pub fn apply(self, p: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        Point::new(a * p.x + c * p.y + e, b * p.x + d * p.y + f)
    }
    /// Return the inverse if the mapping is invertible and finite.
    pub fn inverse(self) -> Option<Self> {
        let [a, b, c, d, e, f] = self.0;
        let det = a * d - b * c;
        if !det.is_finite() || det == 0.0 {
            return None;
        }
        let result = Self([d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det]);
        result.0.iter().all(|n| n.is_finite()).then_some(result)
    }
    /// Axis-aligned bounds of the transformed quadrilateral.
    pub fn bounds(self, r: Rect) -> Rect {
        let p = self.apply(r.origin());
        // Preserve the exact stored extent when only the origin moves.
        // Reconstructing it by subtracting large page coordinates can
        // change its least significant bits, even for the identity.
        if self.0[..4] == [1.0, 0.0, 0.0, 1.0] {
            return Rect::new(p.x, p.y, r.width, r.height);
        }
        // Signed unit axes preserve or exchange the dimensions exactly.
        // Transform the opposite corner only to find the leading
        // edges. Subtracting the corners loses part of a fractional
        // line height, and can even round a thin rule to zero.
        let [a, b, c, d, _, _] = self.0;
        let straight = a.abs() == 1. && b == 0. && c == 0. && d.abs() == 1.;
        let swapped = a == 0. && d == 0. && b.abs() == 1. && c.abs() == 1.;
        if (straight || swapped) && r.width >= 0. && r.height >= 0. {
            let other = self.apply(Point::new(r.right(), r.bottom()));
            let (width, height) = if swapped { (r.height, r.width) } else { (r.width, r.height) };
            return Rect::new(p.x.min(other.x), p.y.min(other.y), width, height);
        }
        [Point::new(r.right(), r.y), Point::new(r.x, r.bottom()), Point::new(r.right(), r.bottom())]
            .into_iter()
            .map(|p| self.apply(p))
            .fold(Rect::new(p.x, p.y, 0.0, 0.0), |a, p| a.union(Rect::new(p.x, p.y, 0.0, 0.0)))
    }
}
