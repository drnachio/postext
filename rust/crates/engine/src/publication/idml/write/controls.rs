//! A placed poster keeps its own link, alternative and editable crop.
//! Paint its controls immediately above it in spread coordinates.
use super::{
    Writer,
    geometry::path_point,
    input::{Path as Style, Rectangle, Stroke},
    native::ink,
};
use crate::{Brush, Path, PathElement, Point, Rect, Result, Transform, publication::sheet_rect, vdt::Video};

fn appearance(brush: Brush, mapping: Transform) -> Style {
    let mut style = Style::default();
    match brush {
        Brush::Fill(c, _) => style.fill = Some(ink(c)),
        Brush::RoundStroke(c, width) | Brush::Stroke(c, width) => {
            let mut stroke =
                Stroke { width_px: width * mapping.0[0].hypot(mapping.0[1]), color: ink(c), ..Default::default() };
            if matches!(brush, Brush::RoundStroke(..)) {
                stroke.cap = "round".into();
                stroke.join = "round".into();
            }
            style.stroke = Some(stroke);
        }
    }
    style
}

impl Writer<'_> {
    pub(super) fn controls(&mut self, out: &mut String, video: &Video, mapping: Transform) -> Result<()> {
        self.cancel.check()?;
        video.plates(|shape, brush, rounded| {
            let style = appearance(brush, mapping);
            if let Some((area, radius)) = rounded {
                let (rect, rotate) = sheet_rect(area, mapping);
                out.push_str(
                    &self.rectangle(&Rectangle { rect, rotate, radius, fill: style.fill, ..Default::default() }, None),
                );
                return Ok(());
            }
            self.polygon(out, &style, |writer, out| {
                match shape {
                    Path::Contours(points) => {
                        for section in points.chunk_by(|_, b| !matches!(b, PathElement::Move(_))) {
                            writer.contour(out, mapping, section.iter().copied());
                        }
                    }
                    Path::Rule(a, b) => {
                        writer.contour(out, mapping, [PathElement::Move(a), PathElement::Line(b)].into_iter())
                    }
                    Path::Rect(rect) => writer.run(out, mapping, rect),
                }
                Ok(())
            })
        })?;
        if let Some(qr) = &video.qr
            && qr.color.color.a != 0
        {
            let style = Style { fill: Some(ink(qr.color.color)), ..Default::default() };
            // A single editable compound polygon. Do not retain four
            // vertices or a string command for every corner of every run.
            self.polygon(out, &style, |writer, out| {
                let ink = qr.ink();
                // Reserve once for the four points per run and the closing
                // tags. Extra digits can grow the string normally. The count
                // visits at most one version-40 matrix (177 by 177).
                let bytes = ink.symbol.runs().count() * 560 + 2048;
                out.try_reserve_exact(bytes).map_err(|_| crate::Error::Limit("IDML poster artwork"))?;
                for (i, rect) in ink.rectangles().enumerate() {
                    if i.is_multiple_of(128) {
                        writer.cancel.check()?;
                    }
                    writer.run(out, mapping, rect);
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    fn run(&self, out: &mut String, mapping: Transform, r: Rect) {
        out.push_str(r#"<GeometryPathType PathOpen="false"><PathPointArray>"#);
        for p in
            [r.origin(), Point::new(r.right(), r.y), Point::new(r.right(), r.bottom()), Point::new(r.x, r.bottom())]
        {
            let p = self.space.to_spread(mapping.apply(p));
            path_point(out, p, p, p);
        }
        out.push_str("</PathPointArray></GeometryPathType>");
    }
}
