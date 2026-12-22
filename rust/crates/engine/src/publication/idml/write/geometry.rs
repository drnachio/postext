//! Translate physical page pixels into spread coordinates measured in
//! PostScript points. The spine is x=0, mid-height is y=0.
use super::{
    input::Sheet,
    markup::{N, numbers},
};
use crate::{Point, Rect};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Margins {
    pub top: f64,
    pub bottom: f64,
    pub inside: f64,
    pub outside: f64,
}
impl Margins {
    pub fn attrs(&self, out: &mut String) {
        write!(
            out,
            r#" Top="{}" Bottom="{}" Left="{}" Right="{}""#,
            N(self.top),
            N(self.bottom),
            N(self.inside),
            N(self.outside)
        )
        .expect("String writer");
    }
}
#[derive(Clone, Debug)]
pub(super) struct Guides {
    pub count: usize,
    pub gutter: f64,
    pub positions: Option<[f64; 4]>,
}
impl Default for Guides {
    fn default() -> Self {
        Self { count: 1, gutter: 12., positions: None }
    }
}
impl Guides {
    pub fn new(page: &Sheet, k: f64) -> Self {
        let text = page.columns.iter().filter(|c| matches!(c.kind.as_str(), "" | "text"));
        let Some(initial) = text.clone().next() else { return Self::default() };
        let mut cols = text.filter(|c| c.band == initial.band).map(|c| c.bbox).collect::<Vec<_>>();
        cols.sort_by(|a, b| a.x.total_cmp(&b.x));
        if cols.len() == 1 {
            let mut sides = page.columns.iter().filter(|c| c.kind == "side" && c.band == initial.band);
            if let Some(side) = sides.next()
                && sides.next().is_none()
            {
                let (l, r) =
                    if side.bbox.x < initial.bbox.x { (side.bbox, initial.bbox) } else { (initial.bbox, side.bbox) };
                let positions = [0., (l.right() - l.x) * k, (r.x - l.x) * k, (r.right() - l.x) * k];
                return Self { count: 2, gutter: (positions[2] - positions[1]).max(0.), positions: Some(positions) };
            }
            return Self::default();
        }
        Self { count: cols.len(), gutter: ((cols[1].x - cols[0].x - cols[0].width) * k).max(0.), positions: None }
    }
    pub fn xml(&self, width: f64, m: Margins) -> String {
        let mut out = format!(r#"<MarginPreference ColumnCount="{}" ColumnGutter="{}""#, self.count, N(self.gutter));
        m.attrs(&mut out);
        let text = (width - m.inside - m.outside).max(0.);
        let each = ((text - self.gutter * (self.count - 1) as f64) / self.count as f64).max(0.);
        let positions = if let Some(custom) = self.positions {
            numbers(custom)
        } else {
            numbers((0..self.count).flat_map(|i| {
                let x = i as f64 * (each + self.gutter);
                [x, x + each]
            }))
        };
        write!(out, r#" ColumnDirection="Horizontal" ColumnsPositions="{positions}"/>"#).expect("String writer");
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Space {
    pub k: f64,
    pub trim: Rect,
    pub left: bool,
    pub width: f64,
    pub height: f64,
    pub margins: Option<Margins>,
}
impl Space {
    pub fn new(page: &Sheet, left: bool) -> Self {
        let trim = page.trim();
        let k = 72. / page.dpi;
        let margins = page.area.map(|area| {
            let l = ((area.x - trim.x) * k).max(0.);
            let r = ((trim.right() - area.x - area.width) * k).max(0.);
            Margins {
                top: ((area.y - trim.y) * k).max(0.),
                bottom: ((trim.bottom() - area.y - area.height) * k).max(0.),
                inside: if left { r } else { l },
                outside: if left { l } else { r },
            }
        });
        Self { k, trim, left, width: trim.width * k, height: trim.height * k, margins }
    }
    pub fn origin(self) -> Point {
        Point::new(if self.left { -self.width } else { 0. }, -self.height / 2.)
    }
    pub fn to_spread(self, pt: Point) -> Point {
        let p = pt - self.trim.origin();
        Point::new(p.x * self.k, p.y * self.k) + self.origin()
    }
    pub fn geometry(self, r: Rect, degrees: f64) -> (String, String) {
        let centre = self.to_spread(r.center());
        let x = r.width * self.k / 2.;
        let y = r.height * self.k / 2.;
        let (s, c) = (degrees * std::f64::consts::PI / 180.).sin_cos();
        let matrix = numbers([c, s, -s, c, centre.x, centre.y]);
        let path = polygon(&[Point::new(-x, -y), Point::new(-x, y), Point::new(x, y), Point::new(x, -y)], false);
        (matrix, path)
    }
}
pub(super) const BEFORE_PATH: &str = "<Properties><PathGeometry>";
pub(super) const AFTER_PATH: &str = "</PathGeometry></Properties>";
pub(super) fn path_point(out: &mut String, a: Point, l: Point, r: Point) {
    if l == a && r == a {
        // Straight edges store the anchor three times. Reuse its exact
        // spelling, including the exchange format's tie-breaking rule.
        out.push_str(r#"<PathPointType Anchor=""#);
        let start = out.len();
        write!(out, "{} {}", N(a.x), N(a.y)).expect("String writer");
        let anchor = start..out.len();
        out.push_str(r#"" LeftDirection=""#);
        out.extend_from_within(anchor.clone());
        out.push_str(r#"" RightDirection=""#);
        out.extend_from_within(anchor);
        out.push_str(r#""/>"#);
        return;
    }
    write!(
        out,
        r#"<PathPointType Anchor="{} {}" LeftDirection="{} {}" RightDirection="{} {}"/>"#,
        N(a.x),
        N(a.y),
        N(l.x),
        N(l.y),
        N(r.x),
        N(r.y)
    )
    .expect("String writer");
}
pub(super) fn polygon(points: &[Point], open: bool) -> String {
    let mut out = format!(r#"{BEFORE_PATH}<GeometryPathType PathOpen="{open}"><PathPointArray>"#);
    for &p in points {
        path_point(&mut out, p, p, p)
    }
    out.push_str("</PathPointArray></GeometryPathType>");
    out.push_str(AFTER_PATH);
    out
}
pub(super) fn inside(r: Rect, p: Point) -> bool {
    p.x >= r.x - 0.5 && p.x <= r.right() + 0.5 && p.y >= r.y - 0.5 && p.y <= r.bottom() + 0.5
}
