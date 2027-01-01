//! Native TeX measurements and immutable, backend-neutral ink.
//! Dimensions are em internally. Ink transforms are in thousandths
//! of an em and y-up until the client requests page-space contours.
mod atoms;
mod boxes;
mod color;
mod enclose;
mod fraction;
mod length;
mod scripts;
mod stretch;
mod strokes;
mod table;

use super::{
    Formula, Node, Tex,
    font::{self, Glyph, Variant},
};
use crate::{Error, Point, Rect, Result, paint::PathElement};
use boxes::{Boxed, Core};
#[cfg(feature = "publication")]
pub(super) use color::read as rgb;
use length::length;
use std::{cell::Cell, sync::Arc};

/// Constraints for a formula. Dimensions are document pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathOptions {
    /// Size of one em.
    pub em: f64,
    /// Optional height cap on inline math. Display equations ignore it.
    pub line_height: Option<f64>,
    /// Width available to a display, including its tag. A top-level
    /// percentage table uses this width. Unconstrained formulas retain
    /// the conventional 80 em reference measure.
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
    /// A colour given in the formula, as red, green and blue.
    Rgb([u8; 3]),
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

/// One drawing operation, in the coordinates of the formula's view box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MathPart<'a> {
    /// An outline or rule and its ink. The path is borrowed for this call.
    Contours(MathFill, &'a [PathElement]),
    /// A positioned character for which the drawing client supplies a face.
    Text(MathText),
}

impl MathPart<'_> {
    /// The ink requested for this outline or character.
    pub fn fill(self) -> MathFill {
        match self {
            Self::Contours(fill, _) => fill,
            Self::Text(t) => t.fill,
        }
    }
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
        self.ink.iter().filter_map(Ink::text)
    }
    /// Visit each path in paint order, in the coordinates of the view
    /// box (positive y down). Use [Self::visit] to include fallback text.
    pub fn paths(&self, mut visit: impl FnMut(MathFill, &[PathElement])) {
        let _: std::result::Result<_, std::convert::Infallible> = self.visit(|part| {
            if let MathPart::Contours(fill, path) = part {
                visit(fill, path)
            }
            Ok(())
        });
    }
    /// Visit paths and fallback characters in paint order, stopping at
    /// the first error. The path buffer is reused between calls. Positions
    /// and sizes are in view box units, with positive y pointing down.
    pub fn visit<E>(
        &self,
        mut visit: impl FnMut(MathPart<'_>) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        let mut path = Vec::new();
        for element in self.ink.iter() {
            if let Some(t) = element.text() {
                visit(MathPart::Text(t))?;
            } else {
                path.clear();
                element.emit(&mut path);
                if !path.is_empty() {
                    visit(MathPart::Contours(element.fill, &path))?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Group(usize),
    Outline(Glyph),
    Rule([i32; 4]),
    /// Contours in thousandths of an em, y-up.
    Path(Arc<[PathElement]>),
    Text(char, Variant),
}
#[derive(Clone, Debug, PartialEq)]
struct Ink {
    // A unit square with an explicit scale stands for a rule.
    shape: Shape,
    origin: Point,
    factor: Point,
    fill: MathFill,
}
impl Ink {
    fn text(&self) -> Option<MathText> {
        match &self.shape {
            Shape::Text(scalar, variant) => Some(MathText {
                scalar: *scalar,
                variant: font::NAMES[variant.0 as usize],
                origin: Point::new(self.origin.x, -self.origin.y),
                em: self.factor.y * 1000.,
                fill: self.fill,
            }),
            _ => None,
        }
    }
    fn emit(&self, v: &mut Vec<PathElement>) {
        use PathElement::*;
        let coord = |n: f64| (n * 1000. + 0.5).floor() / 1000.;
        let map = |p: Point| {
            Point::new(coord(self.origin.x + p.x * self.factor.x), coord(-self.origin.y - p.y * self.factor.y))
        };
        let place = |p| match p {
            Move(p) => Move(map(p)),
            Line(p) => Line(map(p)),
            Quad(a, b) => Quad(map(a), map(b)),
            Cubic(a, b, c) => Cubic(map(a), map(b), map(c)),
            Close => Close,
        };
        match &self.shape {
            Shape::Outline(g) => v.extend(g.outline().map(place)),
            Shape::Path(path) => v.extend(path.iter().copied().map(place)),
            Shape::Rule(q) => {
                let [x, y, w, h] = q.map(|v| v as f64 / 10.);
                v.extend([
                    Move(map(Point::new(x, y))),
                    Line(map(Point::new(x + w, y))),
                    Line(map(Point::new(x + w, y + h))),
                    Line(map(Point::new(x, y + h))),
                    Close,
                ])
            }
            Shape::Group(_) | Shape::Text(..) => {}
        }
    }
}

// MathJax serializes local transforms to decimal hundredths of a
// hundredth of an em, before composing matrices. Resolve binary values
// just below a decimal tie in the same direction as Number.toFixed.
pub(super) fn fixed(n: f64, unit: f64) -> f64 {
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

/// Standalone and parse-time geometry has no enclosing column.
const DEFAULT_MEASURE: f64 = 80.;

/// A full-width display already has a pixel measure. Rounding it to a
/// thousandth of an ex could falsely put the last row over the edge.
fn width_px(w: f64, em: f64, measure: Option<f64>) -> f64 {
    match measure {
        Some(available) if (w * em - available).abs() <= 1e-8 => available,
        _ => ex(w, em),
    }
}

/// More glyphs than any formula has. A row of delimiters is measured twice,
/// which adds up when such rows are nested.
const WORK: u32 = 400_000;

/// Size a delimiter has to reach, set by the outermost element around it.
#[derive(Clone, Copy)]
struct Stretch {
    vertical: bool,
    /// Height and depth to cover, or one length.
    size: [f64; 2],
    pair: bool,
    /// The sign was measured before it grew, and keeps those measures.
    settled: bool,
}
#[derive(Clone, Copy)]
struct Style<'a> {
    em: f64,
    /// Size of the text around it, one in the main size.
    scale: f64,
    /// Size asked for by a command.
    asked: f64,
    variant: Option<Variant>,
    fill: MathFill,
    /// Measure in em of the root. Only a table reached through rows
    /// and transparent wrappers can claim it. Zero inside a cell.
    measure: f64,
    work: &'a Cell<u32>,
}
/// Widths of parts of a formula that is still being read. They are taken in
/// the size the reference reads in, which only lengths in pixels show.
#[derive(Default)]
pub(super) struct Measure(Cell<u32>);
impl Measure {
    /// Width in em of the element itself.
    pub fn width(&self, n: &Node) -> Result<f64> {
        let fill = MathFill::Foreground;
        let style =
            Style { em: 16., scale: 1., asked: 1., variant: None, fill, measure: DEFAULT_MEASURE, work: &self.0 };
        style.child(n).map(|b| b.w)
    }
}
impl Style<'_> {
    fn size(self, level: u8) -> f64 {
        let step = if level == 0 { 1. } else { (1. / 2_f64.sqrt()).powi(level.min(2) as i32).max(8. / self.em) };
        step * self.asked
    }
    fn child(self, n: &Node) -> Result<Boxed> {
        self.layout(n, None)
    }
    fn layout(self, n: &Node, grow: Option<Stretch>) -> Result<Boxed> {
        let mut style = self;
        let token = matches!(n.name, "mi" | "mo" | "mn" | "mtext");
        if n.name == "merror" {
            style.fill = MathFill::Error;
        }
        if let Some(v) = n.attribute("mathvariant") {
            style.variant = Some(Variant::named(v).ok_or_else(|| Error::Unsupported(format!("math variant {v}")))?)
        }
        if let Some(v) = n.attribute("mathsize").filter(|_| token || n.name == "mstyle") {
            style.asked = length(v, 1., 1., self.em)
        }
        if let Some(v) = n.attribute("mathcolor") {
            let source = self.fill == MathFill::Error || n.text.starts_with('\\');
            style.fill = if v == "red" && n.name == "mtext" && source {
                MathFill::Error
            } else {
                color::read(v).map_or(style.fill, MathFill::Rgb)
            }
        }
        if !n.inferred {
            style.scale = style.size(n.tex.level)
        }
        let alone = n.children.len() == 1 && (n.name == "mstyle" || n.tex.is(Tex::ATOM));
        if !(alone || n.name == "mtable" || n.name == "mrow" && !n.tex.is(Tex::ATOM)) {
            style.measure = 0.;
        }
        let mut b = match n.name {
            _ if token => style.token(n, grow)?,
            "mrow" => style.atom(n, grow)?,
            "mstyle" | "mtd" | "merror" => style.row(&n.children, grow)?,
            "mphantom" => {
                let mut b = style.row(&n.children, grow)?;
                b.ink.clear();
                b
            }
            "mspace" => {
                let get = |key| n.attribute(key).map_or(0., |v| style.length(v, 0.));
                Boxed { w: get("width"), h: get("height"), d: get("depth"), ..Boxed::empty() }
            }
            "msup" | "msub" | "msubsup" => style.scripts(n, grow)?,
            "mover" | "munder" | "munderover" => style.limits(n, grow)?,
            "mmultiscripts" => style.corners(n, grow)?,
            "mfrac" => style.fraction(n)?,
            "msqrt" | "mroot" => style.root(n)?,
            "mtable" => style.table(n)?,
            "mpadded" => style.padded(n, grow)?,
            "menclose" => style.enclosed(n)?,
            "maction" => match n.children.first() {
                Some(first) => {
                    let mut b = Boxed::empty();
                    b.append(style.layout(first, grow)?);
                    b.clean()
                }
                None => Boxed::empty().clean(),
            },
            "none" | "mprescripts" => Boxed::empty().clean(),
            _ => return Err(Error::Unsupported(format!("formula element {}", n.name))),
        };
        b.scale = style.scale;
        b.ratio = style.scale / self.scale;
        style.space(n, &mut b);
        style.ground(n, &mut b);
        Ok(b)
    }
    fn length(self, text: &str, whole: f64) -> f64 {
        length(text, whole, self.scale, self.em)
    }
    // A braced group may be set on the axis. It passes on what a script
    // needs to know of the only element in it.
    fn atom(self, n: &Node, grow: Option<Stretch>) -> Result<Boxed> {
        let mut b = self.row(&n.children, grow)?;
        if n.tex.class == 8 && n.tex.is(Tex::ATOM) {
            let up = (b.h + b.d) / 2. + 0.25 - b.h;
            b.h += up;
            b.d -= up;
            b.transform(Point::new(0., pos(up)), 1.);
            b.core = None;
        }
        Ok(b)
    }
    fn padded(self, n: &Node, grow: Option<Stretch>) -> Result<Boxed> {
        let b = self.row(&n.children, grow)?;
        let size = |key: &str, own: Option<f64>| {
            let text = n.attribute(key).unwrap_or("");
            if text.is_empty() {
                return own.unwrap_or(0.);
            }
            let named = [("width", b.w), ("height", b.h), ("depth", b.d)];
            let first = named.into_iter().filter_map(|(k, v)| Some((text.find(k)?, v))).min_by_key(|p| p.0);
            let whole = first.map_or(own.unwrap_or(0.), |p| p.1);
            let v = self.length(text, whole);
            let v = if text.starts_with(['+', '-']) && own.is_some() { v + whole } else { v };
            if own.is_some() { v.max(0.) } else { v }
        };
        let [w, h, d] = [("width", b.w), ("height", b.h), ("depth", b.d)].map(|(k, v)| size(k, Some(v)));
        let (mut x, y) = (size("lspace", None), size("voffset", None));
        let less = (w - b.w).min(0.);
        match n.attribute("data-align") {
            Some("right") => x += w - b.w - less,
            Some("center") => x += (w - b.w - less) / 2.,
            _ => {}
        }
        let core = b.core();
        let mut out = Boxed { w, h, d, core: Some(core), ..Boxed::empty() };
        out.draw(b, x, y);
        Ok(out)
    }
    // A background and the border of a box, both under the contents.
    fn ground(self, n: &Node, b: &mut Boxed) {
        let mut back = n.attribute("mathbackground").and_then(color::read);
        let mut under = vec![];
        if let Some(css) = n.attribute("style") {
            let edge = enclose::Edge::read(css, |v| length(v, 1., b.ratio, self.em));
            back = back.or(edge.back);
            let [top, right, bottom, left] = edge.room();
            b.w += left + right;
            b.h += top;
            b.d += bottom;
            b.dx += left;
            under = edge.draw(b, self.fill)
        }
        if let Some(c) = back.filter(|_| n.name != "mtd" && n.name != "mtr") {
            let mut ground = Boxed::default();
            ground.rule(-b.dx, -b.d, b.w, b.h + b.d, MathFill::Rgb(c));
            ground.ink.append(&mut under);
            under = ground.ink
        }
        b.below(under)
    }
}

impl Formula {
    /// Measure this expression and retain its positioned vector ink.
    /// No font registration, script engine or file access is needed.
    pub fn layout(&self, options: MathOptions) -> Result<MathLayout> {
        let MathOptions { em, line_height, measure } = options;
        if !(1e-12..=1e6).contains(&em)
            || [line_height, measure].into_iter().flatten().any(|x| !(0.0..=1e8).contains(&x))
        {
            return Err(Error::Layout("invalid formula constraints".into()));
        }
        let work = Cell::new(0);
        let style = Style {
            em,
            scale: 1.,
            asked: 1.,
            variant: None,
            fill: if self.root.name == "mrow" { MathFill::Foreground } else { MathFill::Error },
            measure: measure.filter(|_| self.display).map_or(DEFAULT_MEASURE, |px| px / em),
            work: &work,
        };
        let mut b =
            if self.root.name == "mrow" { style.row(&self.root.children, None) } else { style.child(&self.root) }?;
        b.flatten();
        let w = b.w.max(em / 1000.);
        let h = (b.h + b.d).max(em / 1000.);
        if ![w, h, b.h, b.d].iter().all(|n| n.abs() < 1e8) {
            return Err(Error::Limit("formula dimensions"));
        }
        let height = ex(h, em);
        let cap = line_height.unwrap_or(0.);
        let fit = |height: f64| if !self.display && cap > 0. && height > cap { cap / height } else { 1. };
        if !b.labels.is_empty() {
            let mut out = table::tagged(b, em, measure)?;
            out.scale = fit(out.height());
            for v in [&mut out.width, &mut out.ascent, &mut out.depth] {
                *v *= out.scale
            }
            return Ok(out);
        }
        let scale = fit(height);
        let ascent = (height - ex(b.d, em)) * scale;
        Ok(MathLayout {
            width: width_px(w, em, measure.filter(|_| self.display)) * scale,
            ascent,
            depth: height * scale - ascent,
            scale,
            view_box: Rect::new(0., -pos(b.h), pos(w), pos(h)),
            ink: b.ink.into(),
        })
    }
}
