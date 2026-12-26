//! Adapt normalized contours to the geometry shared with the page writer.
use super::{Form, Num, Output, path, sk, transform, usvg};
use crate::{Color, Error, PathElement, Point, Result, Transform};
use std::fmt::Write;
use usvg::{FillRule, LineCap, LineJoin, Node, Paint, PaintOrder, Stroke};

pub(super) fn rgb(c: usvg::Color) -> Color {
    Color::rgb(c.red, c.green, c.blue)
}

fn contours(out: &mut String, p: &sk::Path, t: Transform) -> Result<()> {
    use sk::PathSegment as S;
    let point = |p: sk::Point| t.apply(Point::new(p.x.into(), p.y.into()));
    let segments = p.segments().map(|s| match s {
        S::MoveTo(p) => PathElement::Move(point(p)),
        S::LineTo(p) => PathElement::Line(point(p)),
        S::QuadTo(a, p) => PathElement::Quad(point(a), point(p)),
        S::CubicTo(a, b, p) => PathElement::Cubic(point(a), point(b), point(p)),
        S::Close => PathElement::Close,
    });
    path::contours(out, segments)
}
fn even_odd(p: &usvg::Path) -> bool {
    p.fill().is_some_and(|f| f.rule() == FillRule::EvenOdd)
}
pub(super) fn clip(out: &mut String, c: &usvg::ClipPath) -> Result<()> {
    if let Some(parent) = c.clip_path() {
        clip(out, parent)?
    }
    let mut group = c.root();
    let mut t = transform(c.transform());
    loop {
        t = transform(group.transform()).then(t);
        match group.children() {
            [Node::Group(g)] => group = g,
            [Node::Text(text)] => group = text.flattened(),
            [Node::Path(p)] => {
                contours(out, p.data(), t)?;
                out.push_str(if even_odd(p) { "W* n\n" } else { "W n\n" });
                return Ok(());
            }
            _ => return Err(Error::Unsupported("SVG clip silhouette".into())),
        }
    }
}

fn line_style(out: &mut String, s: &Stroke) -> Result<()> {
    let cap = match s.linecap() {
        LineCap::Butt => 0,
        LineCap::Round => 1,
        LineCap::Square => 2,
    };
    let join = match s.linejoin() {
        LineJoin::Miter => 0,
        LineJoin::Round => 1,
        LineJoin::Bevel => 2,
        LineJoin::MiterClip => return Err(Error::Unsupported("SVG clipped miter".into())),
    };
    writeln!(out, "{} w {cap} J {join} j {} M", Num(s.width().get().into()), Num(s.miterlimit().get().into()))?;
    if let Some(dash) = s.dasharray() {
        out.push('[');
        for &v in dash {
            write!(out, " {}", Num(v.into()))?
        }
        // PDF requires a nonnegative phase. SVG permits a negative offset.
        let cycle: f64 = dash.iter().copied().map(f64::from).sum();
        if cycle <= 0. {
            return Err(Error::Export("zero-length SVG dash cycle".into()));
        }
        let phase = f64::from(s.dashoffset()).rem_euclid(cycle);
        writeln!(out, " ] {} d", Num(phase))?;
    }
    Ok(())
}

impl Output<'_> {
    pub(super) fn svg_path(&mut self, form: &mut Form, p: &usvg::Path) -> Result<()> {
        if !p.is_visible() {
            return Ok(());
        }
        let reverse = p.paint_order() == PaintOrder::StrokeAndFill;
        for stroke in [reverse, !reverse] {
            let (paint, opacity, pen) = if stroke {
                let Some(s) = p.stroke() else { continue };
                (s.paint(), s.opacity(), Some(s))
            } else {
                let Some(f) = p.fill() else { continue };
                (f.paint(), f.opacity(), None)
            };
            let hidden = match paint {
                Paint::Color(c) => self.inks.hides(rgb(*c)),
                _ => self.inks.replay,
            };
            if hidden {
                continue;
            }
            form.data.push_str("q\n");
            let mut keys = String::new();
            if opacity.get() != 1. {
                let a = Num(f64::from(opacity.get()));
                write!(keys, "/ca {a} /CA {a}")?;
            }
            if let Paint::Color(c) = paint {
                let color = rgb(*c);
                if self.inks.overprint(color, false)? {
                    keys.push_str(" /OP true /op true /OPM 1")
                }
                form.state(keys)?;
                self.inks.paint(&mut form.data, color, stroke)?;
                if let Some(s) = pen {
                    line_style(&mut form.data, s)?
                }
                contours(&mut form.data, p.data(), Transform::IDENTITY)?;
                form.data.push_str(if stroke {
                    "S\n"
                } else if even_odd(p) {
                    "f*\n"
                } else {
                    "f\n"
                });
            } else {
                // A shading paints through an arbitrary clip. For a
                // gradient stroke, outline the dashed centre line first.
                let outline;
                let geometry = if let Some(s) = pen {
                    let mut style = s.to_tiny_skia();
                    let dashed;
                    let data = if let Some(d) = style.dash.take() {
                        dashed = p.data().dash(&d, 4.).ok_or_else(|| Error::Export("SVG dashed path".into()))?;
                        &dashed
                    } else {
                        p.data()
                    };
                    outline = data.stroke(&style, 4.).ok_or_else(|| Error::Export("SVG stroke outline".into()))?;
                    &outline
                } else {
                    p.data()
                };
                if let Some(bounds) = geometry.bounds().to_non_zero_rect() {
                    contours(&mut form.data, geometry, Transform::IDENTITY)?;
                    form.data.push_str(if !stroke && even_odd(p) { "W* n\n" } else { "W n\n" });
                    self.shade(form, paint, super::rect(bounds), keys)?;
                }
            }
            form.data.push_str("Q\n");
        }
        Ok(())
    }
}
