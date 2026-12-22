//! Retained balloon contours. The envelope used to place text, the
//! outline used to paint it, and the hull used by the search can differ.
use super::{
    super::{
        polygon::{at, corners, length},
        polygon_bounds,
        stroke::seeded,
    },
    BodyKind, Outline,
    fit::{Axes, LIMIT, expand, fit_superellipse, sample},
    geometry::{
        self, Boundary, N_CORE, Perimeter, closed, dot, finite, perp, polygon, ray_exit, rounded, scale, unit,
        valid_path,
    },
};
use crate::{
    Error,
    PathElement::{self, *},
    Point, Rect, Result,
};
use std::f64::consts::PI;

/// Completed balloon geometry in document pixels. The shape can be
/// positioned without remeasuring text or fitting another ellipse.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    path: Vec<PathElement>,
    hull: Vec<Point>,
    core: Option<Box<[Point; N_CORE]>>,
    ink: Rect,
    bounds: Rect,
    center: Point,
    em: f64,
    axes: Option<Axes>,
    star: bool,
}

impl Body {
    /// Build a single body. Use a [`BodyBuilder`] to retain scratch space
    /// across multiple bodies and candidate shapes.
    pub fn build(ink: &[Rect], em: f64, outline: Outline, seed: &str) -> Result<Self> {
        BodyBuilder::default().build(ink, em, outline, seed)
    }
    /// Native outline, empty for an unpainted body.
    pub fn path(&self) -> &[PathElement] {
        &self.path
    }
    /// Clearance hull, including decorative peaks.
    pub fn hull(&self) -> &[Point] {
        &self.hull
    }
    /// Boundary used for tail and neck attachment. Simple bodies share
    /// this storage with [`Self::hull`].
    pub fn core(&self) -> &[Point] {
        self.core.as_deref().map_or(&self.hull, |points| points.as_slice())
    }
    /// Bounds of the supplied text and ruby rectangles.
    pub fn ink(&self) -> Rect {
        self.ink
    }
    /// Axis-aligned bounds of the clearance hull.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    /// Origin for rays aimed at the speaker and adjacent balloons.
    pub fn center(&self) -> Point {
        self.center
    }
    /// Lettering size in pixels.
    pub fn em(&self) -> f64 {
        self.em
    }
    /// Unperturbed fitted axes of a curved body.
    pub fn axes(&self) -> Option<Axes> {
        self.axes
    }
    /// The hull consists of alternating valleys and peaks.
    pub fn is_star(&self) -> bool {
        self.star
    }
    /// Move the body and all associated coordinates in place, consuming
    /// the previous position. Clone first to retain both positions.
    pub fn translated(mut self, by: Point) -> Result<Self> {
        self.center = self.center + by;
        self.ink = self.ink.translate(by);
        self.bounds = self.bounds.translate(by);
        for p in &mut self.hull {
            *p = *p + by
        }
        if let Some(core) = &mut self.core {
            for p in core.iter_mut() {
                *p = *p + by
            }
        }
        for op in &mut self.path {
            *op = geometry::translate(*op, by)
        }
        self.checked()
    }

    fn checked(self) -> Result<Self> {
        if self.bounds.is_valid()
            && self.ink.is_valid()
            && finite(self.center)
            && self.hull.iter().copied().all(finite)
            && self.core.as_ref().is_none_or(|core| core.iter().copied().all(finite))
            && valid_path(&self.path)
        {
            Ok(self)
        } else {
            Err(Error::Layout("non-finite balloon geometry".into()))
        }
    }

    /// Intersect a ray from the center with the inner boundary. The
    /// result is absent if the direction is undefined or misses the core.
    pub fn exit(&self, toward: Point) -> Option<Boundary> {
        if !finite(toward - self.center) {
            return None;
        }
        let u = unit(toward - self.center);
        let poly = self.core();
        let point = self.center + scale(u, ray_exit(self.center, u, poly)?);
        let (mut best, mut distance) = (0, f64::INFINITY);
        for (i, &p) in poly.iter().enumerate() {
            let d = length(p - point);
            if d < distance {
                distance = d;
                best = i
            }
        }
        let n = poly.len();
        let a = poly[(best + n - 2) % n];
        let b = poly[(best + 2) % n];
        let normal = perp(unit(b - a));
        let normal = if dot(normal, u) < 0. { scale(normal, -1.) } else { normal };
        Some(Boundary { point, normal })
    }
}

/// Reusable scratch space for fitting lettered bodies. Finished
/// [`Body`] values are independent of this builder.
#[derive(Default, Debug)]
pub struct BodyBuilder {
    air: Vec<Point>,
    valleys: Vec<Boundary>,
}

fn count(value: f64, multiple: usize) -> Result<usize> {
    if !value.is_finite() || value < 1. || value > (LIMIT / multiple) as f64 {
        return Err(Error::Limit("balloon contour vertices"));
    }
    Ok(value as usize)
}

// Accumulate the four extrema before computing the dimensions. Repeated
// unions would round an edge after each line of a paragraph.
fn ink_bounds(ink: &[Rect]) -> Result<Rect> {
    if ink.len() > LIMIT / 28 {
        return Err(Error::Limit("balloon clearance points"));
    }
    if ink.is_empty() || ink.iter().any(|r| !r.is_valid()) {
        return Err(Error::Layout("invalid balloon ink rectangles".into()));
    }
    let mut lo = ink[0].origin();
    let mut hi = lo;
    for &r in ink {
        lo.x = lo.x.min(r.x);
        lo.y = lo.y.min(r.y);
        hi.x = hi.x.max(r.right());
        hi.y = hi.y.max(r.bottom());
    }
    Ok(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
}

impl BodyBuilder {
    /// Surround the ink of each line and reading. The seed is a stable
    /// author or script identifier, independent of placement.
    pub fn build(&mut self, ink: &[Rect], em: f64, outline: Outline, seed: &str) -> Result<Body> {
        let ib = ink_bounds(ink)?;
        let n = outline.roundness.unwrap_or(2.2);
        let values = [
            em,
            n,
            outline.padding,
            outline.halo,
            outline.wobble,
            outline.radius.unwrap_or(0.),
            outline.burst_points.unwrap_or(0.),
            outline.burst_depth.unwrap_or(0.),
            outline.burst_depth_ratio.unwrap_or(0.),
        ];
        if !ib.is_valid() || em <= 0. || n <= 0. || outline.padding < 0. || values.iter().any(|x| !x.is_finite()) {
            return Err(Error::Layout("invalid balloon parameters".into()));
        }
        use BodyKind::*;
        if matches!(outline.shape, Rectangle | Rounded | None) {
            let air = if outline.shape == None { outline.halo.max(0.) } else { outline.padding };
            let r = ib.expand(air);
            let hull = corners(r).to_vec();
            let path = match outline.shape {
                None => vec![],
                Rounded => rounded(r, outline.radius.unwrap_or_else(|| (0.6 * em).min(r.height / 2.))),
                _ => polygon(&hull),
            };
            return Body {
                path,
                bounds: polygon_bounds(&hull),
                hull,
                core: Option::None,
                ink: ib,
                center: r.center(),
                em,
                axes: Option::None,
                star: false,
            }
            .checked();
        }
        let center = ib.center();
        expand(&mut self.air, ink, outline.padding);
        let axes = fit_superellipse(&self.air, center, n)?;
        let (path, hull, core) = if outline.shape == Oval {
            let points = sample::<72>(center, axes, n, seed, outline.wobble).to_vec();
            (closed(&points), points, Option::None)
        } else {
            let core = Box::new(sample::<N_CORE>(center, axes, n, seed, 0.));
            let per = Perimeter::new(&core);
            if !per.length().is_finite() || per.length() <= 0. {
                return Err(Error::Layout("invalid balloon perimeter".into()));
            }
            let (path, hull) = match outline.shape {
                Cloud => self.cloud(&per, center, em, seed)?,
                Burst => {
                    let depth = outline.burst_depth.unwrap_or_else(|| match outline.burst_depth_ratio {
                        Some(r) if r != 0. => (r * (axes.a + axes.b) / 2.).min(1.3 * em),
                        _ => 1.1 * em,
                    });
                    let peaks = outline
                        .burst_points
                        .filter(|&k| k >= 5.)
                        .map_or_else(|| (per.length() / (2.1 * em)).round().clamp(9., 26.), f64::round);
                    self.burst(&per, center, count(peaks, 2)?, depth, seed)
                }
                Wavy => {
                    let waves = count((per.length() / (1.7 * em)).round().max(6.), 8)?;
                    let points: Vec<_> = per
                        .samples(waves * 8, 0.)
                        .enumerate()
                        .map(|(i, s)| {
                            s.point + scale(s.normal, 0.16 * em * (1. + super::angle::sin((i as f64 / 8.) * PI * 2.)))
                        })
                        .collect();
                    (closed(&points), points)
                }
                Electric => {
                    let steps = count((2. * (per.length() / (0.9 * em)).round()).max(24.), 1)?;
                    let points: Vec<_> = per
                        .samples(steps, 0.)
                        .enumerate()
                        .map(|(i, s)| s.point + scale(s.normal, if i % 2 == 0 { 0. } else { 0.24 * em }))
                        .collect();
                    (polygon(&points), points)
                }
                _ => unreachable!(),
            };
            (path, hull, Some(core))
        };
        Body {
            path,
            bounds: polygon_bounds(&hull),
            hull,
            core,
            ink: ib,
            center,
            em,
            axes: Some(axes),
            star: outline.shape == Burst,
        }
        .checked()
    }

    fn cloud(&mut self, per: &Perimeter<'_>, c: Point, em: f64, seed: &str) -> Result<(Vec<PathElement>, Vec<Point>)> {
        let mut rnd = seeded(seed, "#cloud");
        let n = count((per.length() / (1.9 * em)).round().max(7.), 2)?;
        let v = &mut self.valleys;
        v.clear();
        v.extend(per.samples(n, rnd()));
        let first = v[0].point;
        for i in 0..n {
            let next = if i + 1 == n { first } else { v[i + 1].point };
            v[i].point = at(v[i].point, next, (rnd() - 0.5) * 0.25);
        }
        let mut path = Vec::with_capacity(n + 2);
        let mut hull = Vec::with_capacity(2 * n);
        path.push(Move(v[0].point));
        for i in 0..n {
            let (a, b) = (v[i].point, v[(i + 1) % n].point);
            let chord = length(a - b);
            let mid = at(a, b, 0.5);
            let out = unit(mid - c);
            let h = chord * (0.36 + rnd() * 0.12);
            let t = unit(b - a);
            let rise = scale(out, h * 1.25);
            let control = scale(t, chord * 0.06);
            path.push(Cubic(a + rise - control, b + rise + control, b));
            hull.extend([a, mid + scale(out, h * 0.95)]);
        }
        path.push(Close);
        Ok((path, hull))
    }

    fn burst(
        &mut self,
        per: &Perimeter<'_>,
        c: Point,
        n: usize,
        depth: f64,
        seed: &str,
    ) -> (Vec<PathElement>, Vec<Point>) {
        let mut rnd = seeded(seed, "#burst");
        let v = &mut self.valleys;
        v.clear();
        v.extend(per.samples(n, rnd()));
        let mut hull = Vec::with_capacity(2 * n);
        for i in 0..n {
            let (a, b) = (v[i], v[(i + 1) % n]);
            let mid = at(a.point, b.point, 0.35 + rnd() * 0.3);
            let dir = unit(unit(mid - c) + scale(unit(a.normal + b.normal), 0.6));
            hull.extend([a.point, mid + scale(dir, depth * (0.55 + rnd() * 0.9))]);
        }
        (polygon(&hull), hull)
    }
}
