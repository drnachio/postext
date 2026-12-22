//! Exact segment predicates. Preserve the addition before subtraction
//! when testing a translated outline close to a panel boundary.
use super::{
    super::{
        TailStyle,
        geometry::{cross, ray_exit_edges, scale, unit},
    },
    Pose, Scene, Target, Unit, Variant,
    clip::closest,
};
use crate::{
    Point, Rect,
    comics::polygon::{corners, edges, length, same_side},
};

pub(super) fn overlaps(r: Rect, b: Rect, pad: f64) -> bool {
    r.x < b.right() + pad && b.x < r.right() + pad && r.y < b.bottom() + pad && b.y < r.bottom() + pad
}
pub(super) fn shrink(r: Rect, f: f64) -> Rect {
    Rect::new(r.x + r.width * f, r.y + r.height * f, r.width * (1. - 2. * f), r.height * (1. - 2. * f))
}
fn moved(poly: &[Point], at: Point) -> impl Iterator<Item = (Point, Point)> + '_ {
    edges(poly).map(move |(a, b)| (a + at, b + at))
}
pub(super) fn contains(p: Point, poly: &[Point], at: Point) -> bool {
    poly.len() >= 3 && same_side(moved(poly, at), p)
}
pub(super) fn near(p: Point, poly: &[Point], at: Point, d: f64) -> bool {
    contains(p, poly, at) || moved(poly, at).any(|(a, b)| length(p - closest(p, a, b)) < d)
}

fn crosses([a, b]: [Point; 2], [c, d]: [Point; 2]) -> bool {
    let side = |p: Point, q: Point, u: Point, v: Point| {
        let first = cross(q - p, u - p);
        let last = cross(q - p, v - p);
        (first > 0.) != (last > 0.) && first != 0. && last != 0.
    };
    side(c, d, a, b) && side(a, b, c, d)
}

pub(super) fn hits(line: [Point; 2], r: Rect) -> bool {
    r.contains(line[0]) || r.contains(line[1]) || edges(&corners(r)).any(|(a, b)| crosses(line, [a, b]))
}
pub(super) fn gap(first: [Point; 2], second: [Point; 2]) -> f64 {
    if crosses(first, second) {
        return 0.;
    }
    let to = |p: Point, [a, b]: [Point; 2]| length(p - closest(p, a, b));
    to(first[0], second).min(to(first[1], second)).min(to(second[0], first)).min(to(second[1], first))
}

pub(super) fn through(line: [Point; 2], v: &Variant<'_>, at: Point) -> bool {
    if !hits(line, v.bounds.translate(at)) {
        return false;
    }
    let turned = v.turned && v.bodies.len() == 1;
    v.bodies.iter().any(|b| {
        let outline = if turned { &v.rim } else { &b.hull };
        moved(outline, at).any(|(a, b)| crosses(line, [a, b])) || (!turned && contains(line[0], &b.core, at))
    })
}

/// The segment used to test a proposed tail against art and other
/// placements. A painted outline can end earlier to clear a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Connector {
    /// Speaker position or point on the edge of the panel.
    pub target: Point,
    /// Attachment point followed by the proposed tip.
    pub segment: [Point; 2],
}

impl Connector {
    pub(super) fn for_pose(scene: &Scene<'_>, item: &Unit<'_>, pose: Pose) -> Option<Self> {
        let target = scene.resolve(item.target, pose.at)?;
        let b = &item.variants[pose.variant].bodies[0];
        let center = b.center + pose.at;
        let dir = unit(target - center);
        let edge = ray_exit_edges(center, dir, moved(&b.core, pose.at)).map_or(center, |t| center + scale(dir, t));
        let gap = length(edge - target);
        let off = matches!(item.target, Target::OffPanel { .. });
        let len = gap.min(0.8 * item.em).max(TailStyle::default().length(gap, item.em, off));
        let tip = edge + scale(unit(target - edge), len);
        Some(Self { target, segment: [edge, tip] })
    }
}
