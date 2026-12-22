use super::{super::geometry::finite, Scene, clip::nearest};
use crate::{
    Error, Point, Rect, Result,
    comics::{point_in_polygon, polygon::corners},
};
use std::collections::HashSet;

/// Logical edge of the panel. Start follows the reading direction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Position {
    /// Start of the top edge.
    TopStart,
    /// Middle of the top edge.
    Top,
    /// End of the top edge.
    TopEnd,
    /// Start of the bottom edge.
    BottomStart,
    /// Middle of the bottom edge.
    Bottom,
    /// End of the bottom edge.
    BottomEnd,
}

impl Position {
    /// Resolve an authored placement keyword.
    pub fn keyword(value: &str) -> Option<Self> {
        Some(match value {
            "top-start" => Self::TopStart,
            "top" => Self::Top,
            "top-end" => Self::TopEnd,
            "bottom-start" => Self::BottomStart,
            "bottom" => Self::Bottom,
            "bottom-end" => Self::BottomEnd,
            _ => return None,
        })
    }

    fn horizontal(self, forward: f64) -> f64 {
        match self {
            Self::TopStart | Self::BottomStart => (1. - forward) / 2.,
            Self::Top | Self::Bottom => 0.5,
            Self::TopEnd | Self::BottomEnd => (1. + forward) / 2.,
        }
    }

    pub(super) fn top(self) -> bool {
        matches!(self, Self::TopStart | Self::Top | Self::TopEnd)
    }
}

impl Scene<'_> {
    /// Find a translation for a fixed position, moving inward for slanted
    /// panels. An optional fraction overrides the physical horizontal
    /// position (zero at left, one at right). A shape that cannot fit
    /// still returns the legacy 400-step fallback for scoring.
    pub fn position(&self, bounds: Rect, position: Position, butt: bool, along: Option<f64>) -> Result<Point> {
        let (poly, area) = if butt { (self.border(), self.butt_bounds) } else { (self.visible(), self.bounds) };
        let x = along.unwrap_or_else(|| position.horizontal(self.forward()));
        if !bounds.is_valid() || !(0. ..=1.).contains(&x) {
            return Err(Error::Layout("invalid lettering edge position".into()));
        }
        let y = if position.top() { 0. } else { 1. };
        let inward = Point::new(
            if x == 0. {
                1.
            } else if x == 1. {
                -1.
            } else {
                0.
            },
            if y == 0. { 1. } else { -1. },
        );
        let mut p = Point::new(
            area.x + x * (area.width - bounds.width) - bounds.x,
            area.y + y * (area.height - bounds.height) - bounds.y,
        );
        if !bounds.translate(p).is_valid() {
            return Err(Error::Layout("non-finite lettering position".into()));
        }
        for _ in 0..400 {
            if corners(bounds.translate(p)).into_iter().all(|c| point_in_polygon(poly, c) || nearest(c, poly).1 < 0.75)
            {
                break;
            }
            p = p + inward;
        }
        Ok(p)
    }
}

/// Geometry needed to generate free positions for one shape variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OriginSpec {
    /// Local outline bounds before translation.
    pub bounds: Rect,
    /// Point target, or a nearby attraction point for a targetless shape.
    pub target: Option<Point>,
    /// Type size in pixels, also the minimum grid spacing.
    pub em: f64,
    /// A sound effect may be centred on its target.
    pub effect: bool,
}

/// Scratch space for stable free-position generation. Reuse across
/// variants or panels. The first point in each half-pixel bin wins.
#[derive(Default, Debug)]
pub struct OriginBuilder {
    seen: HashSet<(u64, u64)>,
    points: Vec<Point>,
}

// ECMAScript rounds halves toward positive infinity, even left of zero.
// Comparing the fraction avoids rounding 0.49999999999999994 up to 1.
fn key(x: f64) -> u64 {
    let v = x * 2.;
    let down = v.floor();
    let rounded = if v - down >= 0.5 { down + 1. } else { down };
    if rounded == 0. { 0 } else { rounded.to_bits() }
}

fn adjust(x: f64, w: f64, start: f64, span: f64) -> f64 {
    if w > span {
        0.
    } else if x < start {
        start - x
    } else if x + w > start + span {
        start + span - (x + w)
    } else {
        0.
    }
}

impl OriginBuilder {
    fn push(&mut self, point: Point) -> Result<()> {
        if !(point.x * 2.).is_finite() || !(point.y * 2.).is_finite() {
            return Err(Error::Layout("non-finite lettering candidate".into()));
        }
        if self.seen.insert((key(point.x), key(point.y))) {
            self.points.push(point)
        }
        Ok(())
    }

    /// Generate target-relative options, the regular grid, then the
    /// nine clamped edge and centre probes, in search order. At most
    /// 65,536 grid points are visited for any one variant.
    pub fn generate(&mut self, scene: &Scene<'_>, spec: OriginSpec) -> Result<&[Point]> {
        let OriginSpec { bounds, target, em, effect } = spec;
        if !bounds.is_valid() || !em.is_finite() || em <= 0. || !target.is_none_or(finite) {
            return Err(Error::Layout("invalid lettering origin request".into()));
        }
        self.seen.clear();
        self.points.clear();
        let area = scene.bounds;
        let clamp = |p: Point| {
            let r = bounds.translate(p);
            p + Point::new(adjust(r.x, r.width, area.x, area.width), adjust(r.y, r.height, area.y, area.height))
        };
        let centre = bounds.center();
        let at = |x, y| Point::new(x, y) - centre;
        let (w, h) = (bounds.width, bounds.height);
        if let Some(t) = target {
            for k in [0.6, 1.2, 2., 3.] {
                for fx in [0., -0.45, 0.45, -0.85, 0.85] {
                    let p = at(t.x + fx * w, t.y - h / 2. - k * em - 0.4 * h);
                    self.push(p)?;
                    self.push(clamp(p))?;
                }
            }
            for side in [-1., 1.] {
                for k in [0., 0.6, 1.2] {
                    let p = at(t.x + side * (w / 2. + 1.5 * em), t.y - k * h);
                    self.push(p)?;
                    self.push(clamp(p))?;
                }
            }
            if effect {
                self.push(at(t.x, t.y))?
            } else {
                for k in [1.2, 2.4] {
                    for fx in [0., -0.45, 0.45] {
                        self.push(at(t.x + fx * w, t.y + h / 2. + k * em))?
                    }
                }
            }
        }
        let step = em.max(area.width.min(area.height) / 12.);
        let first = Point::new(area.x + w / 2., area.y + h / 2.);
        let end = Point::new(area.right() - w / 2. + 1e-6, area.bottom() - h / 2. + 1e-6);
        if first.x <= end.x && first.y <= end.y {
            let advance = |p: f64| if p + step > p { Ok(p + step) } else { Err(Error::Limit("lettering grid step")) };
            let mut visits = 0;
            let mut y = first.y;
            while y <= end.y {
                let mut x = first.x;
                while x <= end.x {
                    visits += 1;
                    if visits > 65_536 {
                        return Err(Error::Limit("lettering candidate grid"));
                    }
                    self.push(at(x, y))?;
                    x = advance(x)?;
                }
                y = advance(y)?;
            }
        }
        for fy in [0., 0.5, 1.] {
            for fx in [0., 0.5, 1.] {
                self.push(clamp(at(
                    area.x + fx * area.width + (0.5 - fx) * w,
                    area.y + fy * area.height + (0.5 - fy) * h,
                )))?;
            }
        }
        Ok(&self.points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quantize_like_math_round() {
        assert_eq!(key(-0.25), key(0.));
        assert_eq!(key(-0.), key(0.));
        assert_ne!(key(0.25), key(0.));
        assert_eq!(key(0.25_f64.next_down()), key(0.));
        assert_ne!(key((-0.25_f64).next_down()), key(0.));
    }
}
