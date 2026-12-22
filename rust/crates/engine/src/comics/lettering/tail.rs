//! Speaker connectors and joins between consecutive bubbles.
use super::{
    super::polygon::{at, length},
    Body, TailKind, TailStyle,
    geometry::{Boundary, circle, cross, dot, finite, perp, polygon, scale, smooth, unit, valid_path},
};
use crate::{
    Error,
    PathElement::{self, *},
    Point, Rect, Result,
};

/// Placement-specific parameters, independent of the speaker's style.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TailOptions {
    /// Let the tail reach a panel boundary.
    pub off_panel: bool,
    /// Stroke thickness in pixels, used to inset a join.
    pub stroke_width: f64,
    /// Signed amount of curvature, typically -1, 0 or 1.
    pub bend: f64,
    /// Optional face to stop short of, in the same frame as the body.
    pub face: Option<Rect>,
}

/// One proposed connection. Discarding a candidate leaves the original
/// body and its outline intact.
#[derive(Clone, Debug, PartialEq)]
pub struct Tail {
    /// Filled outline of the connector or thought bubbles.
    pub path: Vec<PathElement>,
    /// End of the connector, or center of the smallest thought bubble.
    pub tip: Point,
    /// Attachment position, including the base of a replaced spike.
    pub base: Point,
    /// Use in place of the body path if the tail grew out of a burst.
    pub body: Option<Vec<PathElement>>,
}

impl TailStyle {
    /// Proposed length for a given gap and type size, before avoiding
    /// faces and enforcing the minimum visible length.
    pub fn length(self, gap: f64, em: f64, off_panel: bool) -> f64 {
        if off_panel {
            return gap;
        }
        let min = self.gap.unwrap_or(0.5 * em);
        let rest = (gap * (1. - self.reach.unwrap_or(0.55))).max(min).min(min.max(2.5 * em));
        (gap - rest).max(0.)
    }
}

impl Body {
    /// Construct a connector, returning none when disabled, when the
    /// speaker is inside this body or when the gap is too small.
    pub fn tail(&self, target: Point, style: TailStyle, opts: TailOptions) -> Result<Option<Tail>> {
        if style.kind == TailKind::None {
            return Ok(None);
        }
        if !finite(target - self.center())
            || !opts.stroke_width.is_finite()
            || opts.stroke_width < 0.
            || !opts.bend.is_finite()
            || opts.face.is_some_and(|r| !r.is_valid())
            || !style.width.is_finite()
            || style.width < 0.
            || style.reach.is_some_and(|r| !r.is_finite())
            || style.gap.is_some_and(|r| !r.is_finite())
        {
            return Err(Error::Layout("invalid tail parameters".into()));
        }
        let Some(exit) = self.exit(target) else { return Ok(None) };
        let base = exit.point;
        let em = self.em();
        if length(self.center() - target) <= length(self.center() - base) + 0.2 * em {
            return Ok(None);
        }
        let gap = length(base - target);
        let aim = unit(target - base);
        let mut len = style.length(gap, em, opts.off_panel);
        if !opts.off_panel
            && let Some(face) = opts.face
            && let Some(entry) = entry(base, aim, face)
        {
            len = len.min(entry - 0.35 * em);
        }
        if len < 0.8 * em {
            len = gap.min(0.8 * em)
        }
        if len <= 0.2 * em {
            return Ok(None);
        }
        let tip = base + scale(aim, len);
        let tail = if style.kind == TailKind::Bubbles {
            bubbles(base, tip, em)
        } else if self.is_star()
            && matches!(style.kind, TailKind::Wedge | TailKind::Curved)
            && let Some(tail) = self.spike(base, tip, style.kind, opts.bend)
        {
            tail
        } else {
            let inset = 2. * opts.stroke_width + 0.15 * em;
            let half = (0.5 * opts.stroke_width + 1.).max(style.width / 2.);
            let path = if style.kind == TailKind::Zigzag {
                zigzag(base, tip, half, inset, em)
            } else {
                let ctrl = if style.kind == TailKind::Wedge {
                    at(base, tip, 0.5)
                } else {
                    base + scale(exit.normal, (len * 0.5).min(1.6 * em))
                        + scale(perp(aim), opts.bend * (len * 0.12).min(0.6 * em))
                };
                taper(exit, tip, ctrl, half, inset)
            };
            Tail { path, tip, base, body: None }
        };
        if !finite(tail.tip) || !finite(tail.base) || !valid_path(&tail.path) {
            return Err(Error::Layout("non-finite balloon tail".into()));
        }
        Ok(Some(tail))
    }

    fn spike(&self, exit: Point, tip: Point, kind: TailKind, bend: f64) -> Option<Tail> {
        let hull = self.hull();
        let n = hull.len();
        let u = unit(exit - self.center());
        let index = (0..n).step_by(2).find(|&i| {
            let a = hull[i] - self.center();
            let b = hull[(i + 2) % n] - self.center();
            (dot(u, a) > 0. || dot(u, b) > 0.) && cross(u, a) * cross(u, b) <= 0.
        })?;
        let a = hull[index];
        let b = hull[(index + 2) % n];
        let len = length(exit - tip);
        let side = |p: Point, back: bool| {
            let (start, end) = if back { (tip, p) } else { (p, tip) };
            if kind == TailKind::Wedge {
                return Line(end);
            }
            let ctrl = at(p, tip, 0.5) + scale(perp(unit(tip - p)), bend * len * 0.12);
            Cubic(at(start, ctrl, 2. / 3.), at(end, ctrl, 2. / 3.), end)
        };
        let path = vec![Move(a), side(a, false), side(b, true), Close];
        let mut body = Vec::with_capacity(n);
        body.push(Move(hull[0]));
        body.extend(hull[1..=index].iter().chain(&hull[index + 2..]).copied().map(Line));
        body.push(Close);
        Some(Tail { path, tip, base: at(a, b, 0.5), body: Some(body) })
    }

    /// The neck between two bubbles. An empty path denotes a missing
    /// exit (for example, two concentric bodies).
    pub fn neck(&self, other: &Self, stroke_width: f64) -> Result<Vec<PathElement>> {
        if !stroke_width.is_finite() || stroke_width < 0. {
            return Err(Error::Layout("invalid neck stroke".into()));
        }
        let (Some(a), Some(b)) = (self.exit(other.center()), other.exit(self.center())) else { return Ok(vec![]) };
        let em = self.em().min(other.em());
        let dir = unit(b.point - a.point);
        let side = perp(dir);
        let inset = scale(dir, 2. * stroke_width + 0.5 * em);
        let end = 0.55 * em;
        let mid = at(a.point, b.point, 0.5);
        let points = [a.point - inset, a.point, mid, b.point, b.point + inset];
        let widths = [end, end * 0.9, 0.32 * em, end * 0.9, end];
        let left: [_; 5] = std::array::from_fn(|i| points[i] + scale(side, widths[i]));
        let right: [_; 5] = std::array::from_fn(|i| points[4 - i] - scale(side, widths[4 - i]));
        let mut path = Vec::with_capacity(11);
        path.push(Move(left[0]));
        smooth(&mut path, &left);
        path.push(Line(right[0]));
        smooth(&mut path, &right);
        path.push(Close);
        if !valid_path(&path) {
            return Err(Error::Layout("non-finite balloon neck".into()));
        }
        Ok(path)
    }
}

fn entry(origin: Point, dir: Point, rect: Rect) -> Option<f64> {
    let (mut near, mut far) = (0_f64, f64::INFINITY);
    for (p, d, lo, hi) in [(origin.x, dir.x, rect.x, rect.right()), (origin.y, dir.y, rect.y, rect.bottom())] {
        if d.abs() < 1e-12 {
            if p < lo || p > hi {
                return None;
            }
            continue;
        }
        let a = (lo - p) / d;
        let b = (hi - p) / d;
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}

fn taper(exit: Boundary, tip: Point, ctrl: Point, half: f64, inset: f64) -> Vec<PathElement> {
    const STEPS: usize = 10;
    static PROFILE: std::sync::OnceLock<[f64; STEPS]> = std::sync::OnceLock::new();
    let profile = PROFILE.get_or_init(|| std::array::from_fn(|i| pxfm::f_pow(1. - i as f64 / STEPS as f64, 0.9)));
    let base = exit.point;
    let mut left = [tip; STEPS + 1];
    let mut right = left;
    for i in 0..STEPS {
        let t = i as f64 / STEPS as f64;
        let s = 1. - t;
        let c = scale(base, s * s) + scale(ctrl, 2. * t * s) + scale(tip, t * t);
        let side = perp(unit(scale(ctrl - base, 2. * s) + scale(tip - ctrl, 2. * t)));
        let edge = scale(side, half * profile[i]);
        left[i] = c + edge;
        right[i] = c - edge;
    }
    let tangent = perp(exit.normal);
    let inner = base - scale(exit.normal, inset);
    if dot(left[0] - right[0], tangent) < 0. {
        std::mem::swap(&mut left, &mut right);
    }
    right.reverse();
    let mut path = Vec::with_capacity(2 * STEPS + 4);
    path.push(Move(inner + scale(tangent, half)));
    path.push(Line(left[0]));
    smooth(&mut path, &left);
    smooth(&mut path, &right);
    path.push(Line(inner - scale(tangent, half)));
    path.push(Close);
    path
}

fn bubbles(base: Point, tip: Point, em: f64) -> Tail {
    let radii = [0.42 * em, 0.3 * em, 0.2 * em];
    let dir = unit(tip - base);
    let total = length(base - tip);
    let natural = radii[0] + 0.25 * em + 2. * radii[1] + 0.25 * em + radii[2] + 0.25 * em + radii[0] * 0.3;
    let k = (total / natural).clamp(0.6, 1.6);
    let mut path = Vec::with_capacity(18);
    let mut distance = 0.25 * em * k + radii[0];
    let mut last = base;
    for (i, r) in radii.into_iter().enumerate() {
        last = base + scale(dir, distance);
        circle(&mut path, last, r);
        if let Some(next) = radii.get(i + 1) {
            distance += r + 0.3 * em * k + next
        }
    }
    Tail { path, tip: last, base, body: None }
}

fn zigzag(base: Point, tip: Point, half: f64, inset: f64, em: f64) -> Vec<PathElement> {
    let dir = unit(tip - base);
    let len = length(base - tip);
    let kink = scale(perp(dir), (0.8 * em).min(len * 0.22));
    let center = [
        base - scale(dir, inset),
        base,
        base + scale(dir, len * 0.35) + kink,
        base + scale(dir, len * 0.6) - kink,
        tip,
    ];
    let mut points = [tip; 9];
    for (i, width) in [half, half, half * 0.8, half * 0.55].into_iter().enumerate() {
        let edge = scale(perp(unit(center[i + 1] - center[i.saturating_sub(1)])), width);
        points[i] = center[i] + edge;
        points[8 - i] = center[i] - edge;
    }
    polygon(&points)
}
