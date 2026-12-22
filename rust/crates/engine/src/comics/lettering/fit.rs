//! Minimum area superellipse for the measured line and ruby rectangles.
//! Preserve the reference grid of 91 candidate heights and strict first
//! minimum. A change of candidate changes placement, even when the
//! original difference in two powers was sub-pixel.
use super::{
    super::{polygon::corners, stroke::seeded},
    angle,
    geometry::{finite, scale},
};
use crate::{Error, Point, Rect, Result};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

/// Semi-axes of the fitted clearance envelope, before decorative peaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes {
    /// Horizontal radius in pixels.
    pub a: f64,
    /// Vertical radius in pixels.
    pub b: f64,
}

pub(super) const LIMIT: usize = 1 << 20;

/// Find the smallest area among the published trial heights for the
/// given exponent. The bounding points and center share a coordinate
/// system. An ordinary ellipse has exponent 2.
pub fn fit_superellipse(points: &[Point], center: Point, exponent: f64) -> Result<Axes> {
    if points.len() > LIMIT {
        return Err(Error::Limit("balloon clearance points"));
    }
    if points.is_empty() || !finite(center) || exponent <= 0. || !exponent.is_finite() {
        return Err(Error::Layout("invalid superellipse constraints".into()));
    }
    // Precompute the 91 grid multipliers once. Do not generate each
    // height by multiplying the previous one, which rounds differently.
    static STEPS: OnceLock<[f64; 91]> = OnceLock::new();
    let mut max_x = 0_f64;
    let mut max_y = 1_f64;
    for &p in points {
        let d = p - center;
        if !finite(d) {
            return Err(Error::Layout("invalid clearance point".into()));
        }
        max_x = max_x.max(d.x.abs());
        max_y = max_y.max(d.y.abs());
    }
    let b0 = max_y * 1.0005;
    let mut best = Axes { a: 0., b: 0. };
    let mut area = f64::INFINITY;
    let reciprocal = 1. / exponent;
    'height: for &step in STEPS.get_or_init(|| std::array::from_fn(|i| pxfm::f_pow(4., i as f64 / 90.))) {
        let b = b0 * step;
        // Every denominator is at most one. All later heights are
        // larger, so the first strict minimum is already final here.
        if max_x * b >= area {
            break;
        }
        let mut a = 0_f64;
        for &p in points {
            let y = (p.y - center.y).abs() / b;
            let t = 1. - if exponent == 2. { y * y } else { pxfm::f_pow(y, exponent) };
            if t <= 1e-9 {
                continue 'height;
            }
            let width = (p.x - center.x).abs() / if exponent == 2. { t.sqrt() } else { pxfm::f_pow(t, reciprocal) };
            a = a.max(width);
            if a * b >= area {
                continue 'height;
            }
        }
        let candidate = a * b;
        if candidate < area {
            best = Axes { a, b };
            area = candidate;
        }
    }
    if !area.is_finite() {
        return Err(Error::Layout("invalid superellipse area".into()));
    }
    Ok(best)
}

// Seven points around each quarter arc, starting at the top-right.
fn expand(points: &mut Vec<Point>, ink: &[Rect], air: f64) {
    static QUARTERS: OnceLock<[[Point; 7]; 4]> = OnceLock::new();
    let arcs = QUARTERS.get_or_init(|| {
        [-FRAC_PI_2, 0., FRAC_PI_2, PI].map(|start| {
            std::array::from_fn(|k| {
                let angle = start + (k as f64 / 6.) * FRAC_PI_2;
                Point::new(angle::cos(angle), angle::sin(angle))
            })
        })
    });
    points.clear();
    points.reserve(28 * ink.len());
    for &r in ink {
        let [tl, tr, br, bl] = corners(r);
        for (c, arc) in [tr, br, bl, tl].into_iter().zip(arcs) {
            points.extend(arc.iter().map(|&v| c + scale(v, air)));
        }
    }
}

// Reflect the clearance points into one quadrant. A point no farther
// from either axis than a retained point can never increase the trial
// width. Descending y leaves only strictly increasing x values.
pub(super) fn fit_ink(scratch: &mut Vec<Point>, ink: &[Rect], air: f64, center: Point, n: f64) -> Result<Axes> {
    expand(scratch, ink, air);
    for p in &mut *scratch {
        let d = *p - center;
        if !finite(d) {
            return Err(Error::Layout("invalid clearance point".into()));
        }
        *p = Point::new(d.x.abs(), d.y.abs());
    }
    scratch.sort_unstable_by(|a, b| b.y.total_cmp(&a.y).then_with(|| b.x.total_cmp(&a.x)));
    let mut max_x = -1.;
    scratch.retain(|p| {
        if p.x <= max_x {
            return false;
        }
        max_x = p.x;
        true
    });
    fit_superellipse(scratch, Point::ZERO, n)
}

struct Wave {
    k: f64,
    phase: f64,
    amp: f64,
}
struct Wobble {
    waves: [Wave; 3],
    total: f64,
    amount: f64,
}

impl Wobble {
    fn new(seed: &str, amount: f64) -> Self {
        let mut rnd = seeded(seed, "#wobble");
        let waves = [2., 3., 5.].map(|k| Wave { k, phase: rnd() * PI * 2., amp: (0.5 + rnd() * 0.5) / k });
        let total = waves.iter().map(|w| w.amp).sum();
        Self { waves, total, amount }
    }
    fn value(&self, t: f64) -> f64 {
        let sum: f64 = self.waves.iter().map(|w| w.amp * angle::sin(w.k * t + w.phase)).sum();
        self.amount * sum / self.total
    }
}

// Directions and the common 2.2 exponent are independent of text,
// size and seed. Bound the cache to the two fixed sampling grids.
pub(super) const N_OVAL: usize = 72;
pub(super) static OVAL: Ring<N_OVAL> = Ring::new();
pub(super) static DECORATED: Ring<{ super::geometry::N_CORE }> = Ring::new();
pub(super) struct Ring<const N: usize> {
    unit: OnceLock<[Point; N]>,
    standard: OnceLock<[Point; N]>,
}

impl<const N: usize> Ring<N> {
    const fn new() -> Self {
        Self { unit: OnceLock::new(), standard: OnceLock::new() }
    }
    fn angle(i: usize) -> f64 {
        (i as f64 / N as f64) * PI * 2.
    }

    pub fn sample(&self, center: Point, axes: Axes, exponent: f64, seed: &str, amount: f64) -> [Point; N] {
        let unit = self.unit.get_or_init(|| {
            std::array::from_fn(|i| {
                let t = Self::angle(i);
                Point::new(angle::cos(t), angle::sin(t))
            })
        });
        let project = |v: Point| {
            let scale = |f: f64| pxfm::f_pow(f.abs(), 2. / exponent).copysign(f);
            Point::new(scale(v.x), scale(v.y))
        };
        let fixed = if exponent == 2.2 {
            Some(self.standard.get_or_init(|| unit.map(project)))
        } else if exponent == 2. {
            Some(unit)
        } else {
            None
        };
        let wobble = (amount != 0.).then(|| Wobble::new(seed, amount));
        std::array::from_fn(|i| {
            let v = fixed.map_or_else(|| project(unit[i]), |p| p[i]);
            let k = wobble.as_ref().map_or(1., |w| 1. + w.value(Self::angle(i)));
            center + Point::new(k * axes.a * v.x, k * axes.b * v.y)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    // Oracle from the first implementation. No pruning, ordering,
    // height cache, exponent specialization or width bound.
    fn exhaustive(points: &[Point], center: Point, n: f64) -> Axes {
        let height = points.iter().map(|p| (p.y - center.y).abs()).fold(1_f64, f64::max) * 1.0005;
        let mut area = f64::INFINITY;
        let mut axes = Axes { a: 0., b: 0. };
        for i in 0..=90 {
            let b = height * pxfm::f_pow(4., i as f64 / 90.);
            let mut a = 0_f64;
            for p in points {
                let t = 1. - pxfm::f_pow((p.y - center.y).abs() / b, n);
                if t <= 1e-9 {
                    a = f64::INFINITY;
                    break;
                }
                a = a.max((p.x - center.x).abs() / pxfm::f_pow(t, 1. / n));
            }
            if a * b < area {
                axes = Axes { a, b };
                area = a * b;
            }
        }
        axes
    }

    #[test]
    fn pruning_preserves_the_exact_exhaustive_minimum() {
        let mut random = seeded("Ink 🌗 星", "#constraints");
        let mut scratch = Vec::new();
        let mut points = Vec::new();
        for case in 0..128 {
            let n = [1., 1.5, 1.8, 2., 2.2, 2.4, 3.8, 7.25][case % 8];
            let factor = [0.0001, 1., 800., 1e12][(case / 8) % 4];
            let center = Point::new((random() - 0.5) * factor, (random() - 0.5) * factor);
            let ink: Vec<_> = (0..1 + case % 5)
                .map(|_| {
                    Rect::new(
                        (random() - 0.5) * factor,
                        (random() - 0.5) * factor,
                        random() * factor,
                        random() * factor,
                    )
                })
                .collect();
            let air = if case % 3 == 0 { 0. } else { random() * 0.1 * factor };
            expand(&mut points, &ink, air);
            let expected = exhaustive(&points, center, n);
            assert_eq!(fit_superellipse(&points, center, n).unwrap(), expected);
            assert_eq!(fit_ink(&mut scratch, &ink, air, center, n).unwrap(), expected);
            assert!(scratch.windows(2).all(|pair| pair[0].x < pair[1].x && pair[0].y > pair[1].y));
        }
        // Every trial has zero area. Its first height must win.
        let points = [Point::ZERO; 28];
        assert_eq!(fit_superellipse(&points, Point::ZERO, 2.2).unwrap(), Axes { a: 0., b: 1.0005 });
    }
}
