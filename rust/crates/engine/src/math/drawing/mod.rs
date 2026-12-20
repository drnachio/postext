//! Native TeX measurements and immutable, backend-neutral ink.
//! Dimensions are em internally. Ink transforms are in thousandths
//! of an em and y-up until the client requests page-space contours.
mod atoms;
mod scripts;
mod stretch;
mod table;

use super::{
    Formula, Node,
    font::{self, Glyph, Variant},
};
use crate::{Error, Point, Rect, Result, paint::PathElement};
use std::sync::Arc;

/// Constraints for a formula. Dimensions are document pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathOptions {
    /// Size of one em.
    pub em: f64,
    /// Optional height cap on inline math. Display equations ignore it.
    pub line_height: Option<f64>,
    /// Available measure for a tagged display.
    pub measure: Option<f64>,
}
impl MathOptions {
    /// Start with no height or measure constraint.
    pub const fn new(em: f64) -> Self {
        Self { em, line_height: None, measure: None }
    }
}
/// Color of a formula outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MathFill {
    /// Inherit the foreground of the formula.
    #[default]
    Foreground,
    /// Unrecognized source retained by [Formula::inspect].
    Error,
}

/// A character outside the bundled TeX alphabet. The reference renderer
/// leaves these as text. A consumer can provide a face and keep the
/// occupied advance without changing the formula layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathText {
    /// Unicode scalar to draw.
    pub scalar: char,
    /// Local baseline in the same view box as the outlines.
    pub origin: Point,
    /// Size of one em in view box coordinates.
    pub em: f64,
    /// Requested math font variant, such as normal or italic.
    pub variant: &'static str,
    /// Inherited foreground or diagnostic color.
    pub fill: MathFill,
}

/// Immutable measured formula. Baseline metrics are in document pixels.
/// Only compact glyph placements and rules are kept between draws.
#[derive(Clone, Debug, PartialEq)]
pub struct MathLayout {
    /// Inline advance, or the occupied measure for a display.
    pub width: f64,
    /// Distance from the top of the box to the baseline.
    pub ascent: f64,
    /// Distance from the baseline to the bottom of the box.
    pub depth: f64,
    /// Inline shrink factor, one for natural size.
    pub scale: f64,
    /// Drawing coordinates. Map this rectangle to the occupied box.
    pub view_box: Rect,
    ink: Arc<[Ink]>,
}
impl MathLayout {
    /// Total occupied height in document pixels.
    pub fn height(&self) -> f64 {
        self.ascent + self.depth
    }
    /// Number of contours or rules drawn as independent paths.
    pub fn path_count(&self) -> usize {
        self.ink.iter().filter(|i| !matches!(i.shape, Shape::Text(..))).count()
    }
    /// Text for which the drawing client must supply a fallback font.
    /// These characters are excluded from [Self::paths].
    pub fn fallback_text(&self) -> impl Iterator<Item = MathText> + '_ {
        self.ink.iter().filter_map(|i| match i.shape {
            Shape::Text(scalar, variant) => Some(MathText {
                scalar,
                variant: font::NAMES[variant.0 as usize],
                origin: Point::new(i.origin.x, -i.origin.y),
                em: i.factor.y * 1000.,
                fill: i.fill,
            }),
            _ => None,
        })
    }
    /// Visit each path in paint order, in the coordinates of the view
    /// box (positive y down). The buffer is reused between paths.
    pub fn paths(&self, mut visit: impl FnMut(MathFill, &[PathElement])) {
        let _: std::result::Result<_, std::convert::Infallible> = self.visit(|fill, path| {
            if let Some(path) = path {
                visit(fill, path)
            }
            Ok(())
        });
    }
    // A missing path requests the next resolved fallback in paint order.
    pub(crate) fn visit<E>(
        &self,
        mut visit: impl FnMut(MathFill, Option<&[PathElement]>) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        let mut path = Vec::new();
        for element in self.ink.iter() {
            if matches!(element.shape, Shape::Text(..)) {
                visit(element.fill, None)?;
            } else {
                path.clear();
                element.emit(&mut path);
                if !path.is_empty() {
                    visit(element.fill, Some(&path))?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Group(usize),
    Outline(Glyph),
    Rule([i32; 4]),
    Strike(Point),
    Text(char, Variant),
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ink {
    // A unit square with an explicit scale stands for a rule.
    shape: Shape,
    origin: Point,
    factor: Point,
    fill: MathFill,
}
impl Ink {
    fn emit(&self, v: &mut Vec<PathElement>) {
        use PathElement::*;
        let coord = |n: f64| (n * 1000. + 0.5).floor() / 1000.;
        let map = |p: Point| {
            Point::new(coord(self.origin.x + p.x * self.factor.x), coord(-self.origin.y - p.y * self.factor.y))
        };
        if let Shape::Outline(g) = self.shape {
            v.extend(g.outline().map(|p| match p {
                Move(p) => Move(map(p)),
                Line(p) => Line(map(p)),
                Quad(a, b) => Quad(map(a), map(b)),
                Cubic(a, b, c) => Cubic(map(a), map(b), map(c)),
                Close => Close,
            }));
        } else if let Shape::Strike(end) = self.shape {
            let len = end.x.hypot(end.y);
            let normal = Point::new(-end.y * 33.5 / len, end.x * 33.5 / len);
            let snap = |p: Point| Point::new(fixed(p.x, 1000.), fixed(p.y, 1000.));
            v.extend([
                Move(map(snap(normal))),
                Line(map(snap(end + normal))),
                Line(map(snap(end - normal))),
                Line(map(snap(Point::ZERO - normal))),
                Close,
            ]);
        } else if let Shape::Rule(q) = self.shape {
            let [x, y, w, h] = q.map(|v| v as f64 / 10.);
            v.extend([
                Move(map(Point::new(x, y))),
                Line(map(Point::new(x + w, y))),
                Line(map(Point::new(x + w, y + h))),
                Line(map(Point::new(x, y + h))),
                Close,
            ]);
        }
    }
}

// MathJax serializes local transforms to decimal hundredths of a
// hundredth of an em, before composing matrices. Resolve binary values
// just below a decimal tie in the same direction as Number.toFixed.
fn fixed(n: f64, unit: f64) -> f64 {
    let x = n.abs();
    let t = x * unit;
    let v = if t.fract() == 0.5 && x.mul_add(unit, -t) < 0. { t.floor() } else { t.round() };
    (v / unit).copysign(n)
}
fn pos(em: f64) -> f64 {
    fixed(em * 1000., 10.)
}
fn ex(v: f64, em: f64) -> f64 {
    let units = v / 0.442;
    if units.abs() < 0.001 { 0. } else { fixed(units, 1000.) * (em * 0.442) }
}

#[derive(Clone, Copy)]
struct Style {
    column: &'static str,
    em: f64,
    display: bool,
    level: u8,
    cramped: bool,
    variant: Option<Variant>,
    fill: MathFill,
}
impl Style {
    fn size(self) -> f64 {
        if self.level == 0 { 1. } else { (1. / 2_f64.sqrt()).powi(self.level.min(2) as i32).max(8. / self.em) }
    }
    fn script(self, cramped: bool) -> Self {
        Self { level: self.level.saturating_add(1), display: false, cramped: cramped || self.cramped, ..self }
    }
    fn child(self, n: &Node, style: Self) -> Result<Boxed> {
        let mut b = style.layout(n)?;
        b.rescale(style.size() / self.size());
        Ok(b)
    }
    fn layout(self, n: &Node) -> Result<Boxed> {
        let mut style = self;
        if let Some(v) = n.attribute("mathvariant") {
            style.variant = Some(Variant::named(v).ok_or_else(|| Error::Unsupported(format!("math variant {v}")))?)
        }
        if n.attribute("mathcolor") == Some("red") {
            style.fill = MathFill::Error
        }
        match n.name() {
            "mi" | "mo" | "mn" | "mtext" => style.token(n, false),
            "mrow" | "mtd" => style.row(&n.children),
            "mspace" => Ok(Boxed {
                w: length(n, "width", 0.)?,
                h: length(n, "height", 0.)?,
                d: length(n, "depth", 0.)?,
                ..Boxed::default()
            }),
            "mstyle" => {
                let mut next = style;
                if let Some(v) = n.attribute("displaystyle") {
                    next.display = v == "true";
                }
                if let Some(v) = n.attribute("scriptlevel") {
                    next.level = v.parse().unwrap_or(next.level);
                }
                let mut q = next.row(&n.children)?;
                q.rescale(length(n, "mathsize", 1.)? * next.size() / style.size());
                Ok(q)
            }
            "msup" | "msub" | "msubsup" => style.scripts(n),
            "mover" | "munder" | "munderover" => style.limits(n),
            "mfrac" => style.fraction(n),
            "msqrt" | "mroot" => style.sqrt(n),
            "mtable" => style.table(n),
            "mphantom" => {
                let mut b = style.row(&n.children)?;
                b.ink.clear();
                Ok(b)
            }
            "menclose" if n.attribute("notation") == Some("updiagonalstrike") => {
                let body = style.row(&n.children)?;
                let mut b = Boxed { w: body.w + 0.534, h: body.h + 0.267, d: body.d + 0.267, ..Boxed::default() };
                b.put(body, 0.267, 0.);
                b.ink.push(Ink {
                    shape: Shape::Strike(Point::new(pos(b.w - 0.067), pos(b.h + b.d - 0.067))),
                    origin: Point::new(33.5, pos(0.0335 - b.d)),
                    factor: Point::new(1., 1.),
                    fill: style.fill,
                });
                Ok(b)
            }
            "mpadded" => {
                let mut b = style.row(&n.children)?;
                b.w = length(n, "width", b.w)?;
                b.h = length(n, "height", b.h)?;
                b.d = length(n, "depth", b.d)?;
                Ok(b)
            }
            _ => Err(Error::Unsupported(format!("formula element {}", n.name()))),
        }
    }
}
fn length(n: &Node, key: &str, default: f64) -> Result<f64> {
    let Some(s) = n.attribute(key) else { return Ok(default) };
    s.strip_suffix("em")
        .unwrap_or(s)
        .parse::<f64>()
        .ok()
        .filter(|v| v.abs() < 1e5)
        .ok_or_else(|| Error::Unsupported(format!("math length {s}")))
}

#[derive(Default)]
struct Boxed {
    w: f64,
    h: f64,
    d: f64,
    ic: f64,
    sk: f64,
    single: bool,
    large: bool,
    label_y: Vec<f64>,
    accent_below: bool,
    accent_above: bool,
    ink: Vec<Ink>,
}
impl Boxed {
    fn put(&mut self, mut b: Self, x: f64, y: f64) {
        self.w = self.w.max(x + b.w);
        self.h = self.h.max(y + b.h);
        self.d = self.d.max(b.d - y);
        let at = Point::new(pos(x), pos(y));
        b.transform(at, 1.);
        if self.ink.is_empty() {
            self.ink = b.ink;
        } else {
            self.ink.extend(b.ink);
        }
    }
    fn rescale(&mut self, s: f64) {
        if s == 1. {
            return;
        }
        self.w *= s;
        self.h *= s;
        self.d *= s;
        self.ic *= s;
        self.sk *= s;
        self.single = false;
        self.transform(Point::ZERO, fixed(s, 1000.));
    }
    // A group follows its children. When travelling backwards the
    // transform at a parent is known before any of its descendants.
    // This preserves the rounding of nested SVG transforms, without
    // repeatedly translating all the ink in a subtree.
    fn transform(&mut self, origin: Point, scale: f64) {
        if self.ink.is_empty() || origin == Point::ZERO && scale == 1. {
            return;
        }
        let n = self.ink.len();
        let last = &mut self.ink[n - 1];
        if (n == 1 || matches!(last.shape,Shape::Group(count) if count+1==n)) && last.origin == Point::ZERO {
            last.origin = origin;
            last.factor.x *= scale;
            last.factor.y *= scale;
        } else {
            self.ink.push(Ink {
                origin,
                factor: Point::new(scale, scale),
                shape: Shape::Group(n),
                fill: MathFill::Foreground,
            });
        }
    }
    fn flatten(&mut self) {
        let mut stack: Vec<(usize, Point, f64)> = Vec::new();
        for (i, p) in self.ink.iter_mut().enumerate().rev() {
            while stack.last().is_some_and(|(start, ..)| *start > i) {
                stack.pop();
            }
            if let Some((_, at, s)) = stack.last() {
                p.origin.x = at.x + p.origin.x * s;
                p.origin.y = at.y + p.origin.y * s;
                p.factor.x *= s;
                p.factor.y *= s;
            }
            if let Shape::Group(n) = p.shape {
                stack.push((i - n, p.origin, p.factor.x));
            }
        }
        self.ink.retain(|p| !matches!(p.shape, Shape::Group(_)));
    }
    fn scale_ink(&mut self, x: f64, y: f64) {
        for i in &mut self.ink {
            i.origin.x *= x;
            i.factor.x *= x;
            i.origin.y *= y;
            i.factor.y *= y;
        }
    }
    fn rule(&mut self, x: f64, y: f64, w: f64, h: f64, fill: MathFill) {
        if w > 0. && h > 0. {
            self.ink.push(Ink {
                shape: Shape::Rule([x, y, w, h].map(|v| (pos(v) * 10.).round() as i32)),
                origin: Point::ZERO,
                factor: Point::new(1., 1.),
                fill,
            });
        }
    }
}

impl Formula {
    /// Measure this expression and retain its positioned vector ink.
    /// No font registration, script engine or file access is needed.
    pub fn layout(&self, options: MathOptions) -> Result<MathLayout> {
        let MathOptions { em, line_height, measure } = options;
        if !(0.01..=1e6).contains(&em)
            || [line_height, measure].into_iter().flatten().any(|x| !(0.0..=1e8).contains(&x))
        {
            return Err(Error::Layout("invalid formula constraints".into()));
        }
        let style = Style {
            column: "center",
            em,
            display: self.display,
            level: 0,
            cramped: false,
            variant: None,
            fill: MathFill::Foreground,
        };
        let mut b = style.layout(&self.root)?;
        b.flatten();
        let w = b.w.max(em / 1000.);
        let h = (b.h + b.d).max(em / 1000.);
        if ![w, h, b.h, b.d].iter().all(|n| n.abs() < 1e8) {
            return Err(Error::Limit("formula dimensions"));
        }
        let height = ex(h, em);
        if !self.labels.is_empty() {
            return style.tagged(b, &self.labels, measure);
        }
        let cap = line_height.unwrap_or(0.);
        let scale = if !self.display && cap > 0. && height > cap { cap / height } else { 1. };
        let ascent = (height - ex(b.d, em)) * scale;
        Ok(MathLayout {
            width: ex(w, em) * scale,
            ascent,
            depth: height * scale - ascent,
            scale,
            view_box: Rect::new(0., -pos(b.h), pos(w), pos(h)),
            ink: b.ink.into(),
        })
    }
}
