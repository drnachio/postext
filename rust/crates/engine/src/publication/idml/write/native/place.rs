//! Items are laid out on the axes of the text and then stand on the sheet.
//! The axes can be mirrored, turned or made smaller. Words and pictures are
//! turned with them, but never mirrored.
use super::super::input::{Cell, Command, Path, Picture, Rectangle, Rule, Table, Text};
use crate::{Point, Rect, Transform};

fn turned(a: f64, b: f64) -> f64 {
    let r = super::super::frame::turn(a + b);
    if (r - r.round()).abs() < 1e-6 { r.round() } else { r }
}

/// How something laid out on other axes stands on the sheet.
struct Placement {
    map: Transform,
    /// The axes run backwards, so a run starts at its other end.
    flip: bool,
    rotate: f64,
    centre: Point,
    /// The axes of its letters.
    axes: [f64; 4],
    /// Its box before it is turned.
    area: Rect,
    /// How much smaller it is drawn.
    scale: f64,
}

impl Placement {
    fn new(map: Transform, area: Rect) -> Self {
        let m = map.0;
        let det = m[0] * m[3] - m[1] * m[2];
        let flip = det < 0.;
        let axes = if flip { [-m[0], -m[1], m[2], m[3]] } else { [m[0], m[1], m[2], m[3]] };
        let centre = map.apply(area.center());
        let (w, h) = (area.width, area.height);
        Self {
            map,
            flip,
            rotate: axes[1].atan2(axes[0]).to_degrees(),
            centre,
            axes,
            area: Rect::new(centre.x - w / 2., centre.y - h / 2., w, h),
            scale: det.abs().sqrt(),
        }
    }

    /// A point of the layout, on the axes of the letters round the centre.
    fn point(&self, x: f64, y: f64) -> Point {
        let p = self.map.apply(Point::new(x, y));
        let (dx, dy) = (p.x - self.centre.x, p.y - self.centre.y);
        let [a, b, c, d] = self.axes;
        let k = if self.scale > 0. { self.scale * self.scale } else { 1. };
        Point::new(self.centre.x + (a * dx + b * dy) / k, self.centre.y + (c * dx + d * dy) / k)
    }

    fn rect(&self, r: Rect) -> Rect {
        let (a, b) = (self.point(r.x, r.y), self.point(r.right(), r.bottom()));
        Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs())
    }

    /// Its box at the size that it is drawn.
    fn drawn(&self) -> Rect {
        let (w, h) = (self.area.width * self.scale, self.area.height * self.scale);
        Rect::new(self.centre.x - w / 2., self.centre.y - h / 2., w, h)
    }

    /// `own`: the words have a turn of their own, not that of their table.
    fn text(&self, t: &mut Text, own: bool) {
        for line in &mut t.lines {
            let baseline = line.baseline;
            let start = self.point(if self.flip { line.x + line.width } else { line.x }, baseline);
            for run in &mut line.runs {
                let from = run.x;
                run.x = self.point(if self.flip { from + run.width } else { from }, baseline).x;
                // The box of a label covers all its runs.
                if let Some(paint) = run.inline.as_mut().and_then(|i| i.paint.as_mut()) {
                    let at = |key: &str| paint[key].as_f64().unwrap_or(0.);
                    let left = from + at("dx");
                    let ends = [left, left + at("width")].map(|x| self.point(x, baseline).x);
                    paint["dx"] = (ends[0].min(ends[1]) - run.x).into();
                }
            }
            (line.x, line.baseline) = (start.x, start.y);
            if self.flip {
                line.align = match line.align.as_str() {
                    "left" => "right".into(),
                    "right" => "left".into(),
                    _ => std::mem::take(&mut line.align),
                }
            }
        }
        t.clip = t.clip.map(|r| self.rect(r));
        if own {
            t.bbox = self.area;
            t.rotate = turned(t.rotate, self.rotate);
        } else {
            t.bbox = self.rect(t.bbox);
        }
    }
}

pub(super) fn text(map: Transform, mut t: Text) -> Text {
    if map != Transform::IDENTITY {
        Placement::new(map, t.bbox).text(&mut t, true);
    }
    t
}

pub(super) fn picture(map: Transform, mut p: Picture) -> Picture {
    if map != Transform::IDENTITY {
        let place = Placement::new(map, p.rect);
        p.rect = place.drawn();
        p.rotate = turned(p.rotate, place.rotate);
    }
    p
}

fn edges(all: impl Iterator<Item = [f64; 2]>) -> Vec<f64> {
    let mut out: Vec<f64> = all.flatten().collect();
    out.sort_by(f64::total_cmp);
    // Two cells can meet at almost the same place.
    out.dedup_by(|b, a| *b - *a < 0.01);
    out
}

/// The places where the columns of cells start and end.
pub(super) fn columns(t: &Table) -> Vec<f64> {
    edges(t.cells.iter().map(|c| [c.rect.x - t.rect.x, c.rect.right() - t.rect.x]))
}

/// Gives each cell the row and column where it stands. The part of a table
/// that goes on in another column keeps the numbers of the whole table, and a
/// table from right to left counts its columns from the other side.
fn settle(mut t: Table) -> Table {
    let at = |edges: &[f64], x: f64| {
        let far = |i: &usize| (edges[*i] - x).abs();
        (0..edges.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
    };
    let turns = |w: &[Cell]| {
        let (a, b) = (&w[0], &w[1]);
        a.row == b.row && a.col != b.col && (a.col < b.col) == (a.rect.x > b.rect.x)
    };
    t.rtl = t.cells.windows(2).any(turns);
    for c in &mut t.cells {
        let (x, y) = (c.rect.x - t.rect.x, c.rect.y - t.rect.y);
        c.col = at(&t.column_edges, x);
        c.row = at(&t.row_edges, y);
        c.col_span = at(&t.column_edges, x + c.rect.width).saturating_sub(c.col).max(1);
        c.row_span = at(&t.row_edges, y + c.rect.height).saturating_sub(c.row).max(1);
    }
    if t.rtl {
        let columns = t.column_edges.len().saturating_sub(1);
        t.cells.iter_mut().for_each(|c| c.col = columns.saturating_sub(c.col + c.col_span));
        let end = t.column_edges.last().copied().unwrap_or(0.);
        t.column_edges = t.column_edges.iter().rev().map(|x| end - x).collect();
    }
    t
}

pub(super) fn table(map: Transform, mut t: Table) -> Table {
    if map == Transform::IDENTITY {
        return settle(t);
    }
    let place = Placement::new(map, t.rect);
    for cell in &mut t.cells {
        cell.rect = place.rect(cell.rect);
        if let Some(words) = &mut cell.item {
            place.text(words, false);
        }
        if let Some(image) = &mut cell.image {
            image.rect = place.rect(image.rect);
            image.rotate = 0.;
        }
    }
    t.rect = place.area;
    t.column_edges = columns(&t);
    t.row_edges = edges(t.cells.iter().map(|c| [c.rect.y - t.rect.y, c.rect.bottom() - t.rect.y]));
    t.rotate = turned(t.rotate, place.rotate);
    settle(t)
}

pub(super) fn rule(map: Transform, mut r: Rule) -> Rule {
    let (a, b) = (map.apply(Point::new(r.x1, r.y1)), map.apply(Point::new(r.x2, r.y2)));
    (r.x1, r.y1, r.x2, r.y2) = (a.x, a.y, b.x, b.y);
    r.width_px *= map.factor();
    r
}

pub(super) fn rect(map: Transform, mut r: Rectangle) -> Rectangle {
    if map == Transform::IDENTITY {
        return r;
    }
    let place = Placement::new(map, r.rect);
    let turn = turned(0., place.rotate);
    if turn % 90. == 0. {
        r.rect = map.bounds(r.rect);
    } else {
        r.rect = place.drawn();
        r.rotate = turned(r.rotate, turn);
    }
    r.stroke_width_px *= place.scale;
    r.radius *= place.scale;
    r
}

pub(super) fn path(map: Transform, mut p: Path) -> Path {
    if map == Transform::IDENTITY {
        return p;
    }
    let at = |x: &mut f64, y: &mut f64| {
        let to = map.apply(Point::new(*x, *y));
        (*x, *y) = (to.x, to.y);
    };
    for Command { op, x, y, x1, y1, x2, y2 } in p.subpaths.iter_mut().flatten() {
        if op != "Z" {
            at(x, y);
        }
        if matches!(op.as_str(), "Q" | "C") {
            at(x1, y1);
        }
        if op == "C" {
            at(x2, y2);
        }
    }
    p.bbox = map.bounds(p.bbox);
    if let Some(pen) = &mut p.stroke {
        let k = map.factor();
        pen.width_px *= k;
        pen.dash.iter_mut().for_each(|n| *n *= k);
    }
    p
}
