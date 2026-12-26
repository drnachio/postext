use super::{super::geometry::finite, clip};
use crate::{
    Error, Point, Rect, Result,
    comics::{Direction, Writing, polygon_bounds},
};
use std::sync::Arc;

/// A speaker or the reserved sound effect anchor (`sfx`).
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    /// Identifier used in the script.
    pub id: Arc<str>,
    /// Preferred end of a speech tail.
    pub mouth: Point,
    /// Optional target for thoughts.
    pub head: Option<Point>,
    /// Visible part of the face to protect.
    pub face: Option<Rect>,
    /// Whether the mouth is inside the crop.
    pub visible: bool,
}

/// Protected artwork inside the current panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    /// Projected rectangle.
    pub bounds: Rect,
    /// Use the guard penalty when coverage is permitted as a last resort.
    pub guard: bool,
}

/// Artwork that contributes a coverage penalty.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    /// Projected rectangle.
    pub bounds: Rect,
    /// Relative weight, if supplied.
    pub weight: Option<f64>,
    /// Optional speaker who owns the figure.
    pub owner: Option<Arc<str>>,
}

/// Lettering already placed in another panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForeignBox {
    /// Projected bounds.
    pub bounds: Rect,
    /// Approximate by an ellipse when testing overlap.
    pub round: bool,
}

/// Role of a protected region in another panel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtKind {
    /// A face.
    Face,
    /// An exclusion zone.
    Avoid,
    /// A guarded exclusion zone.
    Guard,
}

/// Art from another panel, clipped to its outline and occluders.
#[derive(Clone, Debug, PartialEq)]
pub struct ForeignArt {
    /// Protected rectangle.
    pub bounds: Rect,
    /// Coverage policy.
    pub kind: ArtKind,
    /// Border of the containing panel.
    pub within: Vec<Point>,
    /// Overlaid panels hiding part of this region.
    pub under: Vec<Vec<Point>>,
}

/// Input to the panel solver. Use [`PanelArea::new`] for an unadorned
/// panel. Coordinates already include any image crop and reflection.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelArea {
    /// Physical panel number on the page.
    pub index: usize,
    /// Full convex outline in either winding.
    pub polygon: Vec<Point>,
    /// Artwork slot, before applying page limits.
    pub bounds: Rect,
    /// Distance from a panel edge to ordinary lettering.
    pub inset: f64,
    /// Thickness of the panel stroke in pixels.
    pub border: f64,
    /// Horizontal reading direction.
    pub direction: Direction,
    /// Default writing mode.
    pub writing: Writing,
    /// Language tag used for lettering.
    pub locale: Arc<str>,
    /// Pixels per inch.
    pub dpi: f64,
    /// Speakers and optional sound effect anchor in source order.
    pub anchors: Vec<Anchor>,
    /// Faces without speaker anchors.
    pub faces: Vec<Rect>,
    /// Protected zones.
    pub avoid: Vec<Obstacle>,
    /// Zones whose coverage incurs a penalty.
    pub soft: Vec<Zone>,
    /// Regions to leave clear of lettering.
    pub keep_out: Vec<Rect>,
    /// Neighbouring panel bounds.
    pub neighbours: Vec<Rect>,
    /// Borders of panels drawn on top of this one.
    pub over: Vec<Vec<Point>>,
    /// Visible page limit.
    pub limit: Option<Rect>,
    /// Physical trim.
    pub trim: Option<Rect>,
    /// Entire sheet available to sound effects.
    pub sheet: Option<Rect>,
    /// Earlier panels' placed text.
    pub foreign: Vec<ForeignBox>,
    /// Earlier panels' tail segments.
    pub foreign_tails: Vec<[Point; 2]>,
    /// Artwork in other panels that a protruding balloon could obscure.
    pub foreign_art: Vec<ForeignArt>,
}

impl PanelArea {
    /// Start with English horizontal lettering at 96 dpi and no margins.
    pub fn new(index: usize, polygon: Vec<Point>) -> Self {
        Self {
            index,
            bounds: polygon_bounds(&polygon),
            polygon,
            inset: 0.,
            border: 0.,
            direction: Direction::Ltr,
            writing: Writing::Horizontal,
            locale: "en".into(),
            dpi: 96.,
            anchors: Vec::new(),
            faces: Vec::new(),
            avoid: Vec::new(),
            soft: Vec::new(),
            keep_out: Vec::new(),
            neighbours: Vec::new(),
            over: Vec::new(),
            limit: None,
            trim: None,
            sheet: None,
            foreign: Vec::new(),
            foreign_tails: Vec::new(),
            foreign_art: Vec::new(),
        }
    }

    fn validate(&self) -> Result<()> {
        let valid_poly =
            |poly: &[Point]| poly.len() >= 3 && poly.iter().copied().all(finite) && polygon_bounds(poly).is_valid();
        if !valid_poly(&self.polygon)
            || !self.bounds.is_valid()
            || !self.inset.is_finite()
            || !(self.border.is_finite() && self.border >= 0.)
            || !self.dpi.is_finite()
            || self.dpi <= 0.
            || ![self.limit, self.trim, self.sheet].into_iter().flatten().all(Rect::is_valid)
            || !self.faces.iter().chain(&self.keep_out).chain(&self.neighbours).copied().all(Rect::is_valid)
            || !self.over.iter().all(|p| valid_poly(p))
            || !self
                .anchors
                .iter()
                .all(|a| finite(a.mouth) && a.head.is_none_or(finite) && a.face.is_none_or(Rect::is_valid))
            || !self.avoid.iter().all(|r| r.bounds.is_valid())
            || !self.soft.iter().all(|z| z.bounds.is_valid() && z.weight.is_none_or(f64::is_finite))
            || !self.foreign.iter().all(|r| r.bounds.is_valid())
            || !self.foreign_tails.iter().flatten().copied().all(finite)
            || !self
                .foreign_art
                .iter()
                .all(|r| r.bounds.is_valid() && valid_poly(&r.within) && r.under.iter().all(|p| valid_poly(p)))
        {
            return Err(Error::Layout("invalid lettering panel geometry".into()));
        }
        Ok(())
    }
    /// Clip to the page and find obstacles and contacts once for this panel.
    pub fn scene(&self) -> Result<Scene<'_>> {
        self.validate()?;
        let mut buffer = Vec::new();
        let live = clip::live(&self.polygon, self.limit, &mut buffer)?;
        let visible = clip::inset(&live, self.inset, &mut buffer)?;
        let butt = clip::inset(&live, self.border / 2., &mut buffer)?;
        let bounds = polygon_bounds(if visible.len() < 3 { &live } else { &visible });
        let butt_bounds = polygon_bounds(if butt.len() < 3 { &live } else { &butt });
        if !bounds.is_valid() || !butt_bounds.is_valid() {
            return Err(Error::Layout("invalid lettering inset".into()));
        }
        let trim = self.trim.or(self.limit);
        let edge = trim.map(|r| {
            let dx = self.inset.min(r.width / 2.);
            let dy = self.inset.min(r.height / 2.);
            Rect::new(r.x + dx, r.y + dy, r.width - 2. * dx, r.height - 2. * dy)
        });
        let bleeds = self.limit.is_some_and(|r| {
            self.polygon
                .iter()
                .any(|p| p.x < r.x - 0.5 || p.x > r.right() + 0.5 || p.y < r.y - 0.5 || p.y > r.bottom() + 0.5)
        });
        let mut faces = Vec::with_capacity(self.anchors.len() + self.faces.len());
        let mut mouths = Vec::with_capacity(self.anchors.len());
        for a in &self.anchors {
            faces.extend(a.face);
            if a.visible && &*a.id != "sfx" {
                mouths.push(a.mouth)
            }
        }
        faces.extend_from_slice(&self.faces);
        let contacts = self
            .soft
            .iter()
            .map(|z| {
                z.owner.as_ref().is_some_and(|owner| {
                    let face = self.anchors.iter().find(|a| &a.id == owner).and_then(|a| a.face);
                    face.is_some_and(|f| {
                        self.anchors.iter().any(|a| &a.id != owner && a.face.is_some_and(|r| touching(f, r)))
                    })
                })
            })
            .collect();
        Ok(Scene {
            panel: self,
            live,
            visible,
            butt,
            bounds,
            butt_bounds,
            edge,
            effect_edge: trim.map(|r| self.sheet.unwrap_or(r)),
            bleeds,
            faces,
            mouths,
            contacts,
        })
    }
}

fn touching(a: Rect, b: Rect) -> bool {
    a.x.max(b.x) - a.right().min(b.right()) <= 0.25 * a.width.min(b.width)
        && a.y.max(b.y) - a.bottom().min(b.bottom()) <= 0.25 * a.height.min(b.height)
}

/// Derived geometry of a single panel. Input zones and neighbouring
/// art are borrowed and shared between candidates.
#[derive(Debug, PartialEq)]
pub struct Scene<'a> {
    pub(super) panel: &'a PanelArea,
    live: Vec<Point>,
    visible: Vec<Point>,
    butt: Vec<Point>,
    pub(super) bounds: Rect,
    pub(super) butt_bounds: Rect,
    pub(super) edge: Option<Rect>,
    pub(super) effect_edge: Option<Rect>,
    pub(super) bleeds: bool,
    pub(super) faces: Vec<Rect>,
    pub(super) mouths: Vec<Point>,
    contacts: Box<[bool]>,
}

impl<'a> Scene<'a> {
    /// Unclipped room for deciding which shape lengths to try. The
    /// search itself uses the separately clipped visible polygon.
    pub fn shape_room(&self) -> Result<Rect> {
        if self.panel.inset == 0. {
            return Ok(polygon_bounds(&self.panel.polygon));
        }
        if self.panel.limit.is_none() {
            return Ok(polygon_bounds(&self.visible));
        }
        Ok(polygon_bounds(&clip::inset(&self.panel.polygon, self.panel.inset, &mut Vec::new())?))
    }

    /// Original input including the uncut polygon.
    pub fn panel(&self) -> &'a PanelArea {
        self.panel
    }
    /// Full shape clipped to the page when the intersection has at least three vertices.
    pub fn live(&self) -> &[Point] {
        &self.live
    }
    /// Region with the ordinary lettering margin removed.
    pub fn visible(&self) -> &[Point] {
        if self.visible.len() < 3 { &self.live } else { &self.visible }
    }
    /// Inner edge of the border, for touching captions.
    pub fn border(&self) -> &[Point] {
        if self.butt.len() < 3 { &self.live } else { &self.butt }
    }
    /// Bounds of [`Self::visible`].
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    /// Safe area inside the trim.
    pub fn edge(&self) -> Option<Rect> {
        self.edge
    }
    /// Outer clipping edge for effects.
    pub fn effect_edge(&self) -> Option<Rect> {
        self.effect_edge
    }
    /// True if the panel extends past the page limit by more than half a pixel.
    pub fn bleeds(&self) -> bool {
        self.bleeds
    }
    /// Speaker faces followed by standalone faces.
    pub fn faces(&self) -> &[Rect] {
        &self.faces
    }
    /// Visible mouth positions, excluding the sound effect anchor.
    pub fn mouths(&self) -> &[Point] {
        &self.mouths
    }
    /// Soft zones and whether their owner touches a second face.
    pub fn zones(&self) -> impl ExactSizeIterator<Item = (&Zone, bool)> {
        self.panel.soft.iter().zip(self.contacts.iter().copied())
    }
    /// Sign of forward reading in page coordinates.
    pub fn forward(&self) -> f64 {
        if self.panel.direction == Direction::Ltr { 1. } else { -1. }
    }
}
