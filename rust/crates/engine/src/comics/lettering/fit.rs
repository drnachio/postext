//! Minimum area superellipse for the measured line and ruby rectangles.
//! Preserve the reference grid of 91 candidate heights and strict first
//! minimum. A change of candidate changes placement, even when the
//! original difference in two powers was sub-pixel.
use super::{
    super::{polygon::corners, stroke::seeded},
    geometry::{finite, scale},
};
use crate::{Error, Point, Rect, Result};
use std::f64::consts::{FRAC_PI_2, PI};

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
    let mut max_x = 1_f64;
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
    let mut best = Axes { a: max_x * 2., b: max_y * 2. };
    let mut area = f64::INFINITY;
    for i in 0..=90 {
        let b = b0 * pxfm::f_pow(4., i as f64 / 90.);
        let mut a = 0_f64;
        for &p in points {
            let t = 1. - pxfm::f_pow((p.y - center.y).abs() / b, exponent);
            if t <= 1e-9 {
                a = f64::INFINITY;
                break;
            }
            a = a.max((p.x - center.x).abs() / pxfm::f_pow(t, 1. / exponent));
        }
        if a * b < area {
            best = Axes { a, b };
            area = a * b;
        }
    }
    if !best.a.is_finite() || !best.b.is_finite() || !area.is_finite() {
        return Err(Error::Layout("invalid superellipse area".into()));
    }
    Ok(best)
}

// Seven points around each quarter arc, starting at the top-right.
pub(super) fn expand(points: &mut Vec<Point>, ink: &[Rect], air: f64) {
    points.clear();
    points.reserve(28 * ink.len());
    for &r in ink {
        let [tl, tr, br, bl] = corners(r);
        for (c, start) in [(tr, -FRAC_PI_2), (br, 0.), (bl, FRAC_PI_2), (tl, PI)] {
            for k in 0..=6 {
                let a = start + (k as f64 / 6.) * FRAC_PI_2;
                points.push(c + scale(Point::new(super::angle::cos(a), super::angle::sin(a)), air));
            }
        }
    }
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
        let sum: f64 = self.waves.iter().map(|w| w.amp * super::angle::sin(w.k * t + w.phase)).sum();
        self.amount * sum / self.total
    }
}

pub(super) fn sample<const N: usize>(center: Point, axes: Axes, exponent: f64, seed: &str, amount: f64) -> [Point; N] {
    let wobble = (amount != 0.).then(|| Wobble::new(seed, amount));
    std::array::from_fn(|i| {
        let t = (i as f64 / N as f64) * PI * 2.;
        let k = wobble.as_ref().map_or(1., |w| 1. + w.value(t));
        let axis = |radius: f64, v: f64| k * radius * v.signum() * pxfm::f_pow(v.abs(), 2. / exponent);
        center + Point::new(axis(axes.a, super::angle::cos(t)), axis(axes.b, super::angle::sin(t)))
    })
}
