use super::{
    Writer,
    colors::Paint,
    geometry::{AFTER_PATH, BEFORE_PATH, path_point, polygon},
    inline::corners,
    input::{Command, Path, Rectangle, Rule},
    markup::{Attr, N, attr, numbers},
};
use crate::{PathElement, Point, Transform};
use std::fmt::Write;

pub(super) fn frame_name(name: &str) -> &str {
    if let Some((key, value)) = name.strip_prefix("cp").and_then(|s| s.split_once(':'))
        && !key.is_empty()
        && key.bytes().all(|c| c.is_ascii_digit())
    {
        value
    } else {
        name
    }
}
fn opacity(out: &mut String, a: f64) {
    if a < 1. {
        write!(out, r#"<TransparencySetting><BlendingSetting Opacity="{}"/></TransparencySetting>"#, N(a * 100.))
            .expect("String writer")
    }
}
fn dash(out: &mut String, lengths: &[f64], k: f64) {
    if !lengths.is_empty() {
        attr(out, "StrokeType", "StrokeStyle/$ID/Dashed");
        attr(out, "StrokeDashAndGap", numbers(lengths.iter().map(|n| n * k)))
    }
}
impl Writer<'_> {
    pub(super) fn rect_paint(&mut self, r: &Rectangle) -> (String, Option<f64>) {
        let fill = r.fill.as_deref().and_then(|s| self.colors.paint(s));
        let stroke = r.stroke.as_deref().filter(|_| r.stroke_width_px > 0.).and_then(|s| self.colors.paint(s));
        let mut out = String::new();
        attr(&mut out, "FillColor", Attr(Paint::id(fill.as_ref())));
        attr(&mut out, "StrokeColor", Attr(Paint::id(stroke.as_ref())));
        attr(&mut out, "StrokeWeight", N(if stroke.is_some() { r.stroke_width_px * self.k } else { 0. }));
        if stroke.is_some() {
            attr(&mut out, "StrokeAlignment", "InsideAlignment")
        }
        corners(&mut out, r.radius * self.k);
        Paint::overprint(&mut out, fill.as_ref(), stroke.as_ref());
        (out, fill.or(stroke).map(|p| p.opacity))
    }
    pub(super) fn rectangle(&mut self, r: &Rectangle, name: Option<&str>) -> String {
        let (paint, Some(a)) = self.rect_paint(r) else { return String::new() };
        let (matrix, path) = self.space.geometry(r.rect, r.rotate);
        let mut out = format!(
            r#"<Rectangle Self="{}" ContentType="Unassigned" ItemLayer="ulayer" ItemTransform="{matrix}" AppliedObjectStyle="ObjectStyle/$ID/[None]"{paint}"#,
            self.item_id(r.link.as_ref())
        );
        if let Some(name) = name {
            attr(&mut out, "Name", Attr(name))
        } else if let Some(id) = &r.frame {
            attr(&mut out, "Name", Attr(&format!("{} (box)", frame_name(id))))
        }
        out.push('>');
        out.push_str(&path);
        opacity(&mut out, a);
        out.push_str("</Rectangle>");
        out
    }
    pub(super) fn rule(&mut self, r: &Rule) -> String {
        let Some(p) = self.colors.paint(&r.color).filter(|_| r.width_px > 0.) else { return String::new() };
        let a = self.space.to_spread(Point::new(r.x1, r.y1));
        let b = self.space.to_spread(Point::new(r.x2, r.y2));
        let mut out = format!(
            r#"<GraphicLine Self="{}" ContentType="Unassigned" ItemLayer="ulayer" ItemTransform="1 0 0 1 0 0" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="Swatch/None" StrokeColor="{}" StrokeWeight="{}""#,
            self.item_id(r.link.as_ref()),
            Attr(&p.id),
            N(r.width_px * self.k)
        );
        dash(&mut out, &r.dash, self.k);
        Paint::overprint(&mut out, None, Some(&p));
        out.push_str(r#" LeftLineEnd="None" RightLineEnd="None">"#);
        out.push_str(&polygon(&[a, b], true));
        opacity(&mut out, p.opacity);
        out.push_str("</GraphicLine>");
        out
    }
    pub(super) fn contour(&self, out: &mut String, mapping: Transform, path: impl Iterator<Item = PathElement>) {
        use PathElement::*;
        let mut pts = Vec::<[Point; 3]>::new();
        let mut open = true;
        let at = |p| self.space.to_spread(mapping.apply(p));
        let handle = |a: Point, q: Point| Point::new(a.x + 2. / 3. * (q.x - a.x), a.y + 2. / 3. * (q.y - a.y));
        for cmd in path {
            match cmd {
                Move(p) | Line(p) => pts.push([at(p); 3]),
                Cubic(c1, c2, p) => {
                    if let Some(last) = pts.last_mut() {
                        last[2] = at(c1)
                    }
                    let a = at(p);
                    pts.push([a, at(c2), a]);
                }
                Quad(c, p) => {
                    let q = at(c);
                    if let Some(last) = pts.last_mut() {
                        last[2] = handle(last[0], q)
                    }
                    let a = at(p);
                    pts.push([a, handle(a, q), a]);
                }
                Close => open = false,
            }
        }
        if !open && pts.len() > 1 {
            let last = pts[pts.len() - 1];
            let diff = pts[0][0] - last[0];
            if diff.x.abs() < 0.001 && diff.y.abs() < 0.001 {
                pts[0][1] = last[1];
                pts.pop();
            }
        }
        write!(out, r#"<GeometryPathType PathOpen="{open}"><PathPointArray>"#).expect("String writer");
        for [a, l, r] in pts {
            path_point(out, a, l, r)
        }
        out.push_str("</PathPointArray></GeometryPathType>");
    }
    pub(super) fn path(&mut self, path: &Path) -> crate::Result<String> {
        let mut out = String::new();
        if path.subpaths.iter().any(|p| p.len() > 1) {
            self.polygon(&mut out, path, |writer, out| {
                for cmds in &path.subpaths {
                    if cmds.len() > 1 {
                        writer.contour(out, Transform::IDENTITY, cmds.iter().filter_map(Command::element));
                    }
                }
                Ok(())
            })?;
        }
        Ok(out)
    }
    pub(super) fn polygon(
        &mut self,
        out: &mut String,
        path: &Path,
        draw: impl FnOnce(&Self, &mut String) -> crate::Result<()>,
    ) -> crate::Result<()> {
        let fill = path.fill.as_deref().and_then(|s| self.colors.paint(s));
        let stroke = path.stroke.as_ref().filter(|s| s.width_px > 0.).and_then(|s| self.colors.paint(&s.color));
        if fill.is_none() && stroke.is_none() {
            return Ok(());
        }
        let weight = if stroke.is_some() { path.stroke.as_ref().map_or(0., |s| s.width_px * self.k) } else { 0. };
        write!(
            out,
            r#"<Polygon Self="{}" ContentType="Unassigned" ItemLayer="ulayer" ItemTransform="1 0 0 1 0 0" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="{}" StrokeColor="{}" StrokeWeight="{}""#,
            self.item_id(path.link.as_ref()),
            Attr(Paint::id(fill.as_ref())),
            Attr(Paint::id(stroke.as_ref())),
            N(weight)
        )?;
        if let Some(s) = &path.stroke {
            dash(out, &s.dash, self.k);
            match s.cap.as_str() {
                "round" => attr(out, "EndCap", "RoundEndCap"),
                "square" => attr(out, "EndCap", "ProjectingEndCap"),
                _ => {}
            }
            match s.join.as_str() {
                "round" => attr(out, "EndJoin", "RoundEndJoin"),
                "bevel" => attr(out, "EndJoin", "BevelEndJoin"),
                _ => {}
            }
        }
        Paint::overprint(out, fill.as_ref(), stroke.as_ref());
        out.push('>');
        out.push_str(BEFORE_PATH);
        draw(self, out)?;
        out.push_str(AFTER_PATH);
        opacity(out, fill.or(stroke).map_or(1., |p| p.opacity));
        out.push_str("</Polygon>");
        Ok(())
    }
}

impl From<PathElement> for Command {
    fn from(e: PathElement) -> Self {
        use PathElement::*;
        let zero = Point::new(0., 0.);
        let (op, p, a, b) = match e {
            Move(p) => ("M", p, zero, zero),
            Line(p) => ("L", p, zero, zero),
            Cubic(a, b, p) => ("C", p, a, b),
            Quad(a, p) => ("Q", p, a, zero),
            Close => ("Z", zero, zero, zero),
        };
        Self { op: op.into(), x: p.x, y: p.y, x1: a.x, y1: a.y, x2: b.x, y2: b.y }
    }
}

impl Command {
    fn element(&self) -> Option<PathElement> {
        use PathElement::*;
        let a = Point::new(self.x, self.y);
        let c = Point::new(self.x1, self.y1);
        match self.op.as_str() {
            "M" => Some(Move(a)),
            "L" => Some(Line(a)),
            "C" => Some(Cubic(c, Point::new(self.x2, self.y2), a)),
            "Q" => Some(Quad(c, a)),
            "Z" => Some(Close),
            _ => None,
        }
    }
}
