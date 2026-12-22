//! Exact segment predicates. Preserve the addition before subtraction
//! when testing a translated outline close to a panel boundary.
use super::{
    super::{
        TailStyle,
        fit::N_OVAL,
        geometry::{N_CORE, cross, ray_exit_edges, scale, unit},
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
/// A sample belongs to the union of all bodies of a neighbour.
/// Read each translated edge once, exactly as in the direct predicate.
/// The signs of non-neutral distances occupy separate bits. Test four
/// separated edges first and require the complete set on acceptance.
struct Edges<const N: usize> {
    starts: [Point; N],
    deltas: [Point; N],
}
impl<const N: usize> Edges<N> {
    fn new(poly: &[Point], shift: Point) -> Self {
        let mut starts = [Point::ZERO; N];
        let mut deltas = [Point::ZERO; N];
        for (p, &q) in starts.iter_mut().zip(poly) {
            *p = q + shift
        }
        for i in 0..N {
            deltas[i] = starts[(i + 1) % N] - starts[i]
        }
        Self { starts, deltas }
    }

    fn includes(&self, p: Point) -> bool {
        use crate::comics::polygon::sign_mask;
        let side = |i: usize| {
            let d = cross(self.deltas[i], p - self.starts[i]);
            sign_mask(d)
        };
        let axes = side(0) | side(N / 4) | side(N / 2) | side(3 * N / 4);
        if N == 4 || axes == 3 {
            return axes != 3;
        }
        let mut sides = 0;
        for i in 0..N {
            sides |= side(i)
        }
        sides != 3
    }

    fn record(&self, samples: &[Point], at: Point, inside: &mut [bool]) {
        for (mark, &q) in inside.iter_mut().zip(samples) {
            if !*mark && self.includes(q + at) {
                *mark = true;
            }
        }
    }
}

pub(super) fn count_inside(shape: &Variant<'_>, at: Point, other: &Variant<'_>, shift: Point) -> usize {
    let mut total = 0;
    for samples in shape.samples.chunks(128) {
        let mut covered = [false; 128];
        for body in &other.bodies {
            let poly = body.core.as_ref();
            match poly.len() {
                4 => Edges::<4>::new(poly, shift).record(samples, at, &mut covered),
                N_OVAL => Edges::<N_OVAL>::new(poly, shift).record(samples, at, &mut covered),
                N_CORE => Edges::<N_CORE>::new(poly, shift).record(samples, at, &mut covered),
                _ => {
                    for (mark, &q) in covered.iter_mut().zip(samples) {
                        if !*mark && contains(q + at, poly, shift) {
                            *mark = true;
                        }
                    }
                }
            }
        }
        total += covered[..samples.len()].iter().filter(|&&b| b).count();
    }
    total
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

#[cfg(test)]
mod tests {
    use super::super::Contour;
    use super::*;

    #[test]
    fn translated_batches_agree_with_every_original_edge() {
        let mut square = Vec::new();
        for start in 0..4 {
            for i in 0..N_CORE / 4 {
                let t = i as f64;
                let end = (N_CORE / 4) as f64;
                let (x, y) = match start {
                    0 => (t, 0.),
                    1 => (end, t),
                    2 => (end - t, end),
                    _ => (0., end - t),
                };
                square.push(Point::new(x, y));
            }
        }
        let rotated: Vec<_> = square.iter().map(|p| Point::new(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8)).collect();
        let mut reversed = rotated.clone();
        reversed.reverse();
        let mut warped = rotated.clone();
        warped[12] = Point::new(0.5, -100.);
        let mut thin = square.clone();
        for p in &mut thin {
            p.y *= 1e-14
        }
        let mut short = rotated.clone();
        short.pop();
        let corners = square.iter().step_by(N_CORE / 4).copied().collect();
        let oval = rotated.iter().enumerate().filter_map(|(i, &p)| (i % 4 != 3).then_some(p)).collect::<Vec<_>>();
        assert_eq!(oval.len(), N_OVAL);
        for polygon in [square, rotated, reversed, warped, thin, short, corners, oval] {
            let bounds = crate::comics::polygon_bounds(&polygon);
            let shape = Variant {
                bodies: vec![Contour {
                    core: (&polygon[..]).into(),
                    hull: (&polygon[..]).into(),
                    bounds,
                    center: bounds.center(),
                }],
                bounds,
                samples: (&polygon[..]).into(),
                rim: (&polygon[..]).into(),
                turned: false,
                reshaped: false,
                cost: 0.,
            };
            for shift in [Point::ZERO, Point::new(0.75, -1.125), Point::new(-8e11, 132.125)] {
                for d in [0., 1e-9, -1e-9, 1e-10, -1e-10, 0.001, -0.1, 1.3, 1e7] {
                    let at = shift + Point::new(d, -d);
                    let baseline = |p: Point| same_side(moved(&polygon, shift), p);
                    let expected = polygon.iter().filter(|&&q| baseline(q + at)).count();
                    assert_eq!(count_inside(&shape, at, &shape, shift), expected);
                    let mut joined = shape.clone();
                    joined.bodies.push(shape.bodies[0].clone());
                    joined.samples = polygon.repeat(3).into();
                    assert_eq!(count_inside(&joined, at, &joined, shift), expected * 3);
                    let check = |p: Point| match polygon.len() {
                        N_CORE => Edges::<N_CORE>::new(&polygon, shift).includes(p),
                        N_OVAL => Edges::<N_OVAL>::new(&polygon, shift).includes(p),
                        4 => Edges::<4>::new(&polygon, shift).includes(p),
                        _ => contains(p, &polygon, shift),
                    };
                    for &q in &polygon {
                        assert_eq!(check(q + at), baseline(q + at))
                    }
                }
            }
        }
    }
}
