//! Shapes supplied with a picture. Preserve the crop and the fixed
//! caption bands independently, then intersect them with each text row.
use super::{Content, Item, Rect, fit};
use crate::{Document, Point, vdt::Object};
use serde_json::Value;

const ROWS: usize = 256;
pub(in crate::layout) type Spans = Vec<[f64; 2]>;

fn polygon(spec: &Value) -> Option<&[Value]> {
    let points = spec["contour"]["points"].as_array()?;
    (points.len() >= 3 && points.iter().all(|p| p["x"].is_number() && p["y"].is_number())).then_some(points.as_slice())
}

fn trace(spec: &Value) -> Option<&[Value]> {
    let c = &spec["contour"];
    let t = &c["traced"];
    if spec["kind"] != "bitmap"
        || c["alpha"] == false
        || t["fileId"].as_str()? != spec["bitmap"]["fileId"].as_str().or_else(|| spec["file"].as_str())?
        || (t["threshold"].as_f64()? - c["threshold"].as_f64().unwrap_or(0.5).clamp(0., 1.)).abs() > 1e-6
    {
        return None;
    }
    let rows = t["rows"].as_u64()?;
    let spans = t["spans"].as_array()?;
    (rows > 0 && rows.checked_mul(2)? == spans.len() as u64 && spans.iter().all(Value::is_number))
        .then_some(spans.as_slice())
}

pub(in crate::layout::flow::fixed) fn known(spec: &Value) -> bool {
    polygon(spec).is_some() || trace(spec).is_some()
}

fn fraction(x: f64) -> f64 {
    (x.clamp(0., 1.) * 10_000.).round() / 10_000.
}

pub(in crate::layout) fn rows(spec: &Value) -> Option<Spans> {
    let Some(points) = polygon(spec) else {
        return trace(spec)?.as_chunks::<2>().0.iter().map(|p| Some([p[0].as_f64()?, p[1].as_f64()?])).collect();
    };
    let mut spans = vec![[f64::INFINITY, f64::NEG_INFINITY]; ROWS];
    let point = |p: &Value| Some(Point::new(p["x"].as_f64()?, p["y"].as_f64()?));
    let mut a = point(points.last()?)?;
    for p in points {
        let b = point(p)?;
        let top = a.y.min(b.y);
        let bottom = a.y.max(b.y);
        // Include both rows touched by a vertex exactly on their boundary.
        let first = ((top * ROWS as f64).ceil() as usize).saturating_sub(1);
        let last = (bottom * ROWS as f64).floor() as usize;
        for (r, span) in spans.iter_mut().enumerate().take(last.saturating_add(1)).skip(first) {
            let y0 = r as f64 / ROWS as f64;
            let y1 = (r + 1) as f64 / ROWS as f64;
            if bottom < y0 || top > y1 {
                continue;
            }
            let at = |y| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
            let (x0, x1) = if (b.y - a.y).abs() < 1e-12 { (a.x, b.x) } else { (at(top.max(y0)), at(bottom.min(y1))) };
            span[0] = span[0].min(x0).min(x1);
            span[1] = span[1].max(x0).max(x1);
        }
        a = b;
    }
    for span in &mut spans {
        *span = if span[0] > span[1] { [-1., -1.] } else { span.map(fraction) };
    }
    Some(spans)
}

#[derive(Default)]
pub(in crate::layout) struct Shape {
    pub spans: Vec<Rect>,
    pub area: Option<Rect>,
}

impl Shape {
    fn span(&mut self, r: Rect) {
        if let Some(last) = self.spans.last_mut()
            && (last.x - r.x).abs() < fit::EPS
            && (last.right() - r.right()).abs() < fit::EPS
            && (last.bottom() - r.y).abs() < fit::EPS
        {
            last.height = r.bottom() - last.y;
        } else {
            self.spans.push(r);
        }
    }

    pub(in crate::layout) fn image(&mut self, spans: &Spans, body: Rect, bounds: Rect, crop: Rect, mirrored: bool) {
        if body.y > bounds.y + 0.5 {
            self.span(Rect::new(bounds.x, bounds.y, bounds.width, body.y - bounds.y));
        }
        let count = spans.len() as f64;
        for (r, &[l, h]) in spans.iter().enumerate() {
            if l < 0. || h < 0. {
                continue;
            }
            let top = (r as f64 / count).max(crop.y);
            let bottom = ((r + 1) as f64 / count).min(crop.bottom());
            let left = l.max(crop.x);
            let right = h.min(crop.right());
            if left >= right || top >= bottom {
                continue;
            }
            let u = (left - crop.x) / crop.width;
            let v = (right - crop.x) / crop.width;
            let (u, v) = if mirrored { (1. - v, 1. - u) } else { (u, v) };
            let y = body.y + (top - crop.y) / crop.height * body.height;
            let end = body.y + (bottom - crop.y) / crop.height * body.height;
            self.span(Rect::new(body.x + u * body.width, y, (v - u) * body.width, end - y));
        }
        if bounds.bottom() > body.bottom() + 0.5 {
            self.span(Rect::new(bounds.x, body.bottom(), bounds.width, bounds.bottom() - body.bottom()));
        }
    }
}

pub(super) struct Pictures<'a> {
    pub doc: &'a Document,
    pub dpi: f64,
    pub em: f64,
    pub gap: f64,
    pub mirrored: bool,
}
impl Pictures<'_> {
    pub fn shape(&self, story: &[Item], inner: Rect) -> Shape {
        use crate::layout::objects::Frame;
        let mut shape = Shape::default();
        let mut margin: Option<f64> = None;
        let mut y = inner.y;
        let mut after = None;
        for item in story {
            if let Content::Control(super::Control::Skip(px)) = item.content {
                y += px;
                continue;
            }
            if fit::count(item) == 0 || fit::unseen(item) {
                continue;
            }
            if let Some(last) = after {
                y += fit::spacing(last, item.style.before);
            }
            after = Some(item.style.after);
            let depth = fit::depth(item, 0..fit::count(item));
            let mut bounds = Rect::new(inner.x, y, inner.width, depth);
            y += depth;
            if let Content::Display(d) = &item.content
                && let Some(Object::Image(img)) = d.object.as_deref()
                && let Some(entry) = self.doc.resource(&img.id)
                && !matches!(d.frame, Some(Frame::Turn { .. } | Frame::Upright { .. }))
                && let Some(known) = rows(entry.metadata())
            {
                let spec = &entry.metadata()["contour"]["margin"];
                let m = crate::style::dim(spec, self.dpi, self.em, self.gap).max(0.);
                margin = Some(margin.unwrap_or_default().max(m));
                if let Some(Frame::Narrow { offset, width, .. }) = d.frame {
                    bounds.x += if self.mirrored { inner.width - offset - width } else { offset };
                    bounds.width = width;
                }
                let mut body = img.bounds;
                if self.mirrored {
                    body.x = bounds.width - body.right()
                }
                let crop = img.crop.unwrap_or(Rect::new(0., 0., 1., 1.));
                shape.image(&known, body.translate(bounds.origin()), bounds, crop, self.mirrored);
            } else if bounds.width > 0. && bounds.height > 0. {
                shape.span(bounds);
            }
        }
        if let Some(gap) = margin {
            for span in &mut shape.spans {
                *span = span.expand(gap);
            }
            shape.area = shape.spans.iter().copied().reduce(Rect::union);
        } else {
            shape.spans.clear();
        }
        shape
    }
}
