//! Recover source-space holes from imposed recto and verso contours.
use super::super::super::geometry::{PathPoint, rectangle};
use super::*;
use std::fmt::Write;

pub(super) fn mirror(path: &Path, width: f64) -> Path {
    path.transformed(Transform([-1., 0., 0., 1., width, 0.]))
}
pub(super) fn bounds(path: &Path) -> Option<Bounds> {
    Bounds::of(path.points.iter().map(|p| p.anchor))
}
fn near(p: Point, q: Point, e: f64) -> bool {
    (p.x - q.x).abs() <= e && (p.y - q.y).abs() <= e
}
pub(super) fn data(path: &Path, origin: Point) -> String {
    let Some(first) = path.points.first() else { return String::new() };
    let xy = |p: Point| format!("{} {}", rounded(p.x - origin.x, 1000.), rounded(p.y - origin.y, 1000.));
    let mut out = format!("M{}", xy(first.anchor));
    let mut segment = |a: &PathPoint, b: &PathPoint, finish: bool| {
        if near(a.right, a.anchor, 0.001) && near(b.left, b.anchor, 0.001) {
            if !finish {
                let _ = write!(out, " L{}", xy(b.anchor));
            }
        } else {
            let _ = write!(out, " C{} {} {}", xy(a.right), xy(b.left), xy(b.anchor));
        }
    };
    for edge in path.points.windows(2) {
        segment(&edge[0], &edge[1], false)
    }
    if !path.open
        && let Some(last) = path.points.last()
    {
        segment(last, first, true);
        out.push_str(" Z")
    }
    out
}
fn ellipse(path: &Path, b: Bounds) -> bool {
    if path.points.len() != 4 {
        return false;
    }
    let c = b.center();
    [(c.x, b.top), (b.right, c.y), (c.x, b.bottom), (b.left, c.y)].into_iter().all(|(x, y)| {
        path.points.iter().any(|p| near(p.anchor, Point::new(x, y), 0.5) && !near(p.left, p.anchor, 0.001))
    })
}
fn options(item: &Item) -> Option<[f64; 4]> {
    if item.kind != ItemKind::Rectangle {
        return None;
    }
    let attrs = &item.props.attrs;
    let radii = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map(|edge| {
        if attrs.get(&format!("{edge}CornerOption")).is_some_and(|v| !v.is_empty() && v != "None") {
            attrs
                .get(&format!("{edge}CornerRadius"))
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.)
                .unwrap_or(0.)
        } else {
            0.
        }
    });
    radii.iter().any(|r| *r > 0.).then_some(radii)
}
fn corners(path: &Path, b: Bounds, e: f64) -> Option<[f64; 4]> {
    if path.open || !(4..=8).contains(&path.points.len()) {
        return None;
    }
    let anchors = path.points.iter().map(|v| v.anchor);
    if !anchors.clone().all(|p| {
        (p.x - b.left).abs() <= e
            || (p.x - b.right).abs() <= e
            || (p.y - b.top).abs() <= e
            || (p.y - b.bottom).abs() <= e
    }) {
        return None;
    }
    let half = b.width().min(b.height()) / 2. + e;
    let mut radii = [0.; 4];
    for (i, (x, y)) in
        [(b.left, b.top), (b.right, b.top), (b.right, b.bottom), (b.left, b.bottom)].into_iter().enumerate()
    {
        if anchors.clone().any(|q| near(q, Point::new(x, y), e)) {
            continue;
        }
        let (mut dx, mut dy) = (f64::INFINITY, f64::INFINITY);
        for p in anchors.clone() {
            if (p.y - y).abs() <= e {
                dx = dx.min((p.x - x).abs())
            }
            if (p.x - x).abs() <= e {
                dy = dy.min((p.y - y).abs())
            }
        }
        if !dx.is_finite() || !dy.is_finite() || (dx - dy).abs() > e.max(0.02 * dx) || dx > half {
            return None;
        }
        radii[i] = (dx + dy) / 2.;
    }
    Some(radii)
}
pub(super) struct Hole {
    pub kind: &'static str,
    pub b: Bounds,
    pub radius: f64,
    pub d: String,
}
impl Hole {
    pub fn classify(path: &Path, item: &Item) -> Option<Self> {
        let b = bounds(path)?;
        if b.width() <= 0. || b.height() <= 0. {
            return None;
        }
        let shape = |kind, radius| Self { kind, b, radius, d: String::new() };
        if let Some(b) = rectangle(std::slice::from_ref(path)) {
            let r = options(item).unwrap_or_default().into_iter().fold(0., f64::max);
            return Some(Self { b, ..shape(if r > 0. { "roundRect" } else { "rect" }, r) });
        }
        if ellipse(path, b) {
            return Some(shape(if (b.width() - b.height()).abs() <= 0.5 { "circle" } else { "ellipse" }, 0.));
        }
        if let Some(rs) = corners(path, b, 0.5) {
            if rs.iter().all(|v| *v > 0. && (*v - rs[0]).abs() <= 0.5) {
                return Some(shape("roundRect", rs.iter().sum::<f64>() / 4.));
            }
            if rs == [0.; 4] {
                return Some(shape("rect", 0.));
            }
        }
        Some(Self { d: data(path, Point::new(b.left, b.top)), ..shape("path", 0.) })
    }
}
pub(super) fn outline(o: &Die<'_>, pages: &[&Page], rtl: bool) -> Option<(&'static str, Value)> {
    let b = pages[o.page].bounds;
    let (w, h) = (b.width(), b.height());
    let trim = Bounds::from_edges([0., 0., h, w]);
    let recto = o.page.is_multiple_of(2);
    if let Some(radii) = options(o.item).or_else(|| corners(&o.path, trim, 1.)) {
        let n = radii.iter().filter(|v| **v > 0.).count();
        if n == 0 {
            return None;
        }
        let radius = radii.iter().sum::<f64>() / (n as f64);
        let even = radii.iter().all(|r| *r == 0. || (*r - radius).abs() < 0.5);
        let fore = if recto != rtl { [1, 2] } else { [0, 3] };
        if even && n == 4 {
            return Some(("corners", json!({"radius":mm(radius),"edges":"all"})));
        }
        if even && n == 2 && fore.into_iter().all(|i| radii[i] > 0.) {
            return Some(("corners", json!({"radius":mm(radius)})));
        }
    }
    if let Some(v) = o.label.as_deref()
        && v.id == "#outline"
        && !v.d.is_empty()
    {
        return Some(("outline", json!({"d":v.d,"viewBox":v.view_box.unwrap_or([1.,1.])})));
    }
    let mirrored;
    let path = if recto {
        &o.path
    } else {
        mirrored = mirror(&o.path, w);
        &mirrored
    };
    Some(("outline", json!({"d":data(path,Point::default()),"viewBox":[rounded(w,1000.),rounded(h,1000.)]})))
}
