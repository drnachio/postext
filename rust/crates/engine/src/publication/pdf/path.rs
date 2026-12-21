use super::file::Num;
use crate::{Path, PathElement, Point, Rect, Result, Transform};
use std::fmt::Write;

pub(super) fn transform(s: &mut String, t: Transform) -> Result<()> {
    if t != Transform::IDENTITY {
        let [a, b, c, d, e, f] = t.0.map(Num);
        writeln!(s, "{a} {b} {c} {d} {e} {f} cm")?
    }
    Ok(())
}
pub(super) fn rect(s: &mut String, r: Rect) -> Result<()> {
    writeln!(s, "{} {} {} {} re", Num(r.x), Num(r.y), Num(r.width), Num(r.height))?;
    Ok(())
}
pub(super) fn points(r: Rect, scale: f64) -> Rect {
    Rect::new(r.x * scale, r.y * scale, r.width * scale, r.height * scale)
}

pub(super) fn path(s: &mut String, p: Path<'_>, scale: f64) -> Result<()> {
    let point = |p: Point| Point::new(p.x * scale, p.y * scale);
    match p {
        Path::Rect(r) => rect(s, points(r, scale))?,
        Path::Rule(a, b) => {
            writeln!(s, "{} {} m {} {} l", Num(a.x * scale), Num(a.y * scale), Num(b.x * scale), Num(b.y * scale))?
        }
        Path::Contours(seq) => contours(
            s,
            seq.iter().map(|&v| match v {
                PathElement::Move(p) => PathElement::Move(point(p)),
                PathElement::Line(p) => PathElement::Line(point(p)),
                PathElement::Quad(q, p) => PathElement::Quad(point(q), point(p)),
                PathElement::Cubic(a, b, p) => PathElement::Cubic(point(a), point(b), point(p)),
                PathElement::Close => PathElement::Close,
            }),
        )?,
    }
    Ok(())
}
pub(super) fn contours(s: &mut String, seq: impl IntoIterator<Item = PathElement>) -> Result<()> {
    let mut last = Point::ZERO;
    let mut start = last;
    for step in seq {
        match step {
            PathElement::Move(p) => {
                writeln!(s, "{} {} m", Num(p.x), Num(p.y))?;
                start = p;
                last = p
            }
            PathElement::Line(p) => {
                writeln!(s, "{} {} l", Num(p.x), Num(p.y))?;
                last = p
            }
            PathElement::Quad(q, p) => {
                let a = Point::new((last.x + 2. * q.x) / 3., (last.y + 2. * q.y) / 3.);
                let b = Point::new((p.x + 2. * q.x) / 3., (p.y + 2. * q.y) / 3.);
                cubic(s, a, b, p)?;
                last = p
            }
            PathElement::Cubic(a, b, p) => {
                cubic(s, a, b, p)?;
                last = p
            }
            PathElement::Close => {
                s.push_str("h\n");
                last = start
            }
        }
    }
    Ok(())
}
fn cubic(s: &mut String, a: Point, b: Point, p: Point) -> Result<()> {
    writeln!(s, "{} {} {} {} {} {} c", Num(a.x), Num(a.y), Num(b.x), Num(b.y), Num(p.x), Num(p.y))?;
    Ok(())
}
/// Physical page space has a downward y axis. PDF coordinates start at
/// the lower left of the sheet. Include the fragment mapping exactly once.
pub(super) fn bounds(r: Rect, scale: f64, height: f64) -> String {
    format!(
        "[{} {} {} {}]",
        Num(r.x * scale),
        Num((height - r.bottom()) * scale),
        Num(r.right() * scale),
        Num((height - r.y) * scale)
    )
}

/// Table rules have independent butt ends. Closing a rectangle instead
/// leaves a mitered protrusion at the outer four corners of the table.
pub(super) fn cell(s: &mut String, r: Rect) -> Result<()> {
    let [x, y, right, bottom] = [r.x, r.y, r.right(), r.bottom()].map(Num);
    writeln!(s, "{x} {y} m {right} {y} l S")?;
    writeln!(s, "{x} {bottom} m {right} {bottom} l S")?;
    writeln!(s, "{x} {y} m {x} {bottom} l S")?;
    writeln!(s, "{right} {y} m {right} {bottom} l")?;
    Ok(())
}
