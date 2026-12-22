//! Candidate shapes contain only the geometry required for placement.
//! They can borrow the complete bodies used for rendering later.
use super::{
    super::{
        Body,
        geometry::{finite, ray_exit, scale, unit},
    },
    OriginSpec, Position, Scene,
};
use crate::{
    Error, Point, Rect, Result,
    comics::{Direction, Edge, Role},
};
use std::{borrow::Cow, ops::Range, sync::Arc};

/// Physical or reading-relative panel side.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PanelSide {
    /// The left in LTR and the right in RTL.
    Start,
    /// The right in LTR and the left in RTL.
    End,
    /// An absolute side.
    Edge(Edge),
}
impl PanelSide {
    /// Resolve a side against the panel's direction.
    pub fn physical(self, direction: Direction) -> Edge {
        match (self, direction) {
            (Self::Edge(side), _) => side,
            (Self::Start, Direction::Ltr) | (Self::End, Direction::Rtl) => Edge::Left,
            _ => Edge::Right,
        }
    }
}

/// A speaker target. Explicit coordinates and references to a face
/// have different effects on penalties for crossing that figure.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Target {
    /// Caption or other object without a connector.
    #[default]
    None,
    /// An authored location, independent of all speaker anchors.
    Point(Point),
    /// The mouth of the anchor at this zero-based panel index.
    Mouth(usize),
    /// The head of the anchor at this zero-based panel index.
    Head(usize),
    /// An off-panel voice. Try a point, then a side, then the nearest edge.
    OffPanel {
        /// Point in the direction of the speaker.
        toward: Option<Point>,
        /// Preferred side.
        side: Option<PanelSide>,
    },
}

impl Target {
    pub(super) fn anchor(self) -> Option<usize> {
        match self {
            Self::Mouth(i) | Self::Head(i) => Some(i),
            _ => None,
        }
    }

    fn check(self, scene: &Scene<'_>) -> Result<()> {
        let valid = match self {
            Self::None => true,
            Self::Point(p) => finite(p),
            Self::Mouth(i) => i < scene.panel.anchors.len(),
            Self::Head(i) => scene.panel.anchors.get(i).is_some_and(|a| a.head.is_some()),
            Self::OffPanel { toward, .. } => toward.is_none_or(finite),
        };
        if !valid {
            return Err(Error::Layout("invalid lettering target".into()));
        }
        Ok(())
    }

    pub(super) fn point(self, scene: &Scene<'_>) -> Option<Point> {
        match self {
            Self::Mouth(i) => Some(scene.panel.anchors[i].mouth),
            Self::Head(i) => scene.panel.anchors[i].head,
            Self::Point(p) => Some(p),
            _ => None,
        }
    }
}

impl Scene<'_> {
    /// Find a target for a tail from the proposed translation of a shape.
    /// Missing anchors and missing head locations are errors.
    pub fn target(&self, target: Target, at: Point) -> Result<Option<Point>> {
        target.check(self)?;
        if !finite(at) {
            return Err(Error::Layout("invalid lettering origin".into()));
        }
        Ok(self.resolve(target, at))
    }

    pub(super) fn resolve(&self, target: Target, at: Point) -> Option<Point> {
        let Target::OffPanel { toward, side } = target else { return target.point(self) };
        let exit = |p: Point| {
            let u = unit(p - at);
            ray_exit(at, u, self.live()).map(|t| at + scale(u, t))
        };
        if let Some(p) = toward.and_then(exit) {
            return Some(p);
        }
        if let Some(side) = side {
            let b = self.panel.bounds;
            let probe = match side.physical(self.panel.direction) {
                Edge::Left => Point::new(b.x - 1e4, at.y),
                Edge::Right => Point::new(b.right() + 1e4, at.y),
                Edge::Top => Point::new(at.x, b.y - 1e4),
                Edge::Bottom => Point::new(at.x, b.bottom() + 1e4),
            };
            if let Some(p) = exit(probe) {
                return Some(p);
            }
        }
        Some(super::clip::nearest(at, self.live()).0)
    }
}

/// One balloon within a joined utterance, in local coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour<'a> {
    /// Polygon for outline crossings.
    pub hull: Cow<'a, [Point]>,
    /// Convex interior for proximity, ray and overlap tests.
    pub core: Cow<'a, [Point]>,
    /// Tight outline bounds.
    pub bounds: Rect,
    /// Tail ray origin before translation.
    pub center: Point,
}

impl<'a> From<&'a Body> for Contour<'a> {
    fn from(body: &'a Body) -> Self {
        Self { hull: body.hull().into(), core: body.core().into(), bounds: body.bounds(), center: body.center() }
    }
}

/// An alternative shape and arrangement, without the text or paint data.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant<'a> {
    /// Bodies in speech order. The first is the tail source.
    pub bodies: Vec<Contour<'a>>,
    /// Bounds of all bodies including any turn or skew.
    pub bounds: Rect,
    /// Samples of the filled area.
    pub samples: Cow<'a, [Point]>,
    /// Samples of the outside contour.
    pub rim: Cow<'a, [Point]>,
    /// True for a nonzero rotation or skew of the lettering.
    pub turned: bool,
    /// Whether this is a shape fallback.
    pub reshaped: bool,
    /// Penalty for the arrangement of a joined group.
    pub cost: f64,
}

impl Variant<'_> {
    fn valid(&self) -> bool {
        let points = |p: &[Point]| p.iter().copied().all(finite);
        !self.bodies.is_empty()
            && self.bounds.is_valid()
            && self.cost.is_finite()
            && points(&self.samples)
            && points(&self.rim)
            && self.bodies.iter().all(|b| {
                b.bounds.is_valid()
                    && finite(b.center)
                    && b.hull.len() >= 3
                    && b.core.len() >= 3
                    && points(&b.hull)
                    && points(&b.core)
            })
    }
}

/// One independently placeable speech group, caption, note or effect.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit<'a> {
    /// Stable source identifier within the panel.
    pub id: Arc<str>,
    /// Script reading priority.
    pub order: usize,
    /// Positioning and reading-order policy.
    pub role: Role,
    /// Shape alternatives ordered by preference.
    pub variants: Vec<Variant<'a>>,
    /// Preferred connector destination.
    pub target: Target,
    /// Authored centre of the primary body.
    pub pin: Option<Point>,
    /// Requested edge or corner.
    pub position: Option<Position>,
    /// Align to the inside of a stroke when a position is specified.
    pub butt: bool,
    /// Permit crossing the panel edge during fallback.
    pub break_border: bool,
    /// Half-open UTF-16 source range, in the caller's coordinate space.
    pub source: Range<usize>,
    /// Preferred neighbourhood for a sound effect.
    pub near: Option<Point>,
    /// Identity used for contact costs.
    pub speaker: Option<Arc<str>>,
    /// Type size in page pixels.
    pub em: f64,
}

impl<'a> Unit<'a> {
    /// A freely placed item without a target, pin or fallback.
    pub fn new(id: impl Into<Arc<str>>, order: usize, role: Role, em: f64, variants: Vec<Variant<'a>>) -> Self {
        Self {
            id: id.into(),
            order,
            role,
            variants,
            target: Target::None,
            pin: None,
            position: None,
            butt: false,
            break_border: false,
            source: 0..0,
            near: None,
            speaker: None,
            em,
        }
    }

    pub(super) fn spec(&self, scene: &Scene<'_>, vi: usize) -> OriginSpec {
        OriginSpec {
            bounds: self.variants[vi].bounds,
            target: self.target.point(scene).or(self.near),
            em: self.em,
            effect: self.role == Role::Sound,
        }
    }

    pub(super) fn check(&self, scene: &Scene<'_>) -> Result<()> {
        self.target.check(scene)?;
        let area = self.em * self.em;
        if self.em <= 0.
            || area == 0.
            || !area.is_finite()
            || self.variants.is_empty()
            || self.source.start > self.source.end
            || !self.variants.iter().all(Variant::valid)
            || !self.pin.is_none_or(finite)
            || !self.near.is_none_or(finite)
        {
            return Err(Error::Layout("invalid lettering placement unit".into()));
        }
        Ok(())
    }
}

/// Relaxations applied to a candidate. Effects and pins have
/// separate edge constraints at every level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    /// Keep the body inside its margins and avoid protected art.
    #[default]
    Strict,
    /// Allow a deliberate border break where the author permits it.
    Border,
    /// Also allow covering ordinary exclusion zones at a cost.
    Cover,
}

/// An indexed position in an immutable set of placement units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Index into the input units.
    pub unit: usize,
    /// Shape index within that unit.
    pub variant: usize,
    /// Translation into page space.
    pub at: Point,
    /// Policy used to evaluate the placement.
    pub level: Level,
}

/// A validated set of shapes to compare against one immutable scene.
/// No glyph or outline is copied when evaluating another origin.
#[derive(Debug)]
pub struct Contest<'a> {
    pub(super) scene: &'a Scene<'a>,
    pub(super) units: &'a [Unit<'a>],
    pub(super) first: Option<usize>,
}

impl Scene<'_> {
    /// Validate geometry, anchor links and unique item identities once.
    pub fn contest<'a>(&'a self, units: &'a [Unit<'a>]) -> Result<Contest<'a>> {
        let mut first: Option<usize> = None;
        for (i, u) in units.iter().enumerate() {
            u.check(self)?;
            if units[..i].iter().any(|other| other.id == u.id) {
                return Err(Error::Layout("duplicate lettering unit".into()));
            }
            if !matches!(u.role, Role::Sound | Role::Note) {
                first = Some(first.map_or(u.order, |v| v.min(u.order)))
            }
        }
        Ok(Contest { scene: self, units, first })
    }
}

impl Contest<'_> {
    /// Origin request for one validated variant.
    pub fn origins(&self, index: usize, variant: usize) -> Result<OriginSpec> {
        self.lookup(index, variant)?;
        Ok(self.units[index].spec(self.scene, variant))
    }

    pub(super) fn lookup(&self, index: usize, vi: usize) -> Result<&Variant<'_>> {
        self.units
            .get(index)
            .and_then(|u| u.variants.get(vi))
            .ok_or_else(|| Error::Layout("unknown lettering variant".into()))
    }
}
