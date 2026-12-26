//! Boxes drawn as outlines: with a radius of its own for each corner, a
//! border for each side, a graded fill, or a tab that grows out of them.
//!
//! An outline goes clockwise from corner to corner. A border is drawn inside
//! it. Its inner edge is the outline with each side moved in by the width of
//! its border, so that a round corner becomes tighter and the hollow where a
//! tab meets the box becomes wider.
use super::{Ink, PathElement, Shape, Winding, outline::KAPPA};
use crate::{Color, Point, Rect, Transform};

/// Top left, top right, bottom right and bottom left.
pub(crate) type Radii = [f64; 4];
/// The border of the top, right, bottom and left sides.
pub(crate) type Borders = [Option<(Color, f64)>; 4];

pub(crate) const TOP: usize = 0;
pub(crate) const RIGHT: usize = 1;
pub(crate) const BOTTOM: usize = 2;
pub(crate) const LEFT: usize = 3;

/// Corners and sides once a map has turned over or turned their box.
pub(crate) fn turned(radii: Radii, borders: Borders, map: Transform) -> (Radii, Borders) {
    let [a, b, c, d, ..] = map.0;
    let place = |list: [(f64, f64); 4], (x, y): (f64, f64)| {
        let (x, y) = (a * x + c * y, b * x + d * y);
        let near = |i: usize| list[i].0 * x + list[i].1 * y;
        (0..4).max_by(|&i, &j| near(i).total_cmp(&near(j))).unwrap_or(0)
    };
    let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
    let sides = [(0., -1.), (1., 0.), (0., 1.), (-1., 0.)];
    let mut out = (radii, borders);
    for i in 0..4 {
        out.0[place(corners, corners[i])] = radii[i];
        out.1[place(sides, sides[i])] = borders[i];
    }
    out
}

/// A tab closer than this to a side of its box stands on it.
const FLUSH: f64 = 0.5;

/// A tab that stands on the top or the foot of a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tab {
    pub foot: bool,
    /// Its left and right ends.
    pub ends: [f64; 2],
    pub height: f64,
    /// Its outer corners.
    pub radii: [f64; 2],
    /// Radius of the hollow where it meets the box.
    pub fillet: f64,
}

#[derive(Clone, Copy)]
struct Corner {
    at: Point,
    radius: f64,
    hollow: bool,
}

/// The curve of a corner, from the edge that arrives to the one that leaves.
#[derive(Clone, Copy)]
struct Bend {
    p: [Point; 4],
    flat: bool,
}

/// `sides[i]` tells on which side of the box is the edge that leaves the
/// corner `i`.
pub(crate) struct Outline {
    corners: Vec<Corner>,
    sides: Vec<usize>,
}

/// Where a tab stands once it fits in its box.
struct Seat {
    a: f64,
    b: f64,
    flush: [bool; 2],
    /// Corners of the box at the side of the tab.
    corners: [f64; 2],
    radii: [f64; 2],
    fillets: [f64; 2],
}

impl Tab {
    fn seat(&self, r: Rect, radii: Radii) -> Seat {
        let a = self.ends[0].min(r.right()).max(r.x);
        let b = self.ends[1].min(r.right()).max(a);
        let gaps = [a - r.x, r.right() - b];
        let flush = gaps.map(|g| g <= FLUSH);
        let own = if self.foot { [radii[3], radii[2]] } else { [radii[0], radii[1]] };
        let hollow = [0, 1].map(|i| if flush[i] { 0. } else { self.fillet.min(gaps[i] / 2.) });
        let corners = [0, 1].map(|i| if flush[i] { 0. } else { own[i].min(gaps[i] - hollow[i]) });
        let most = hollow[0].max(hollow[1]).min(self.height).max(0.);
        let radii = self.radii.map(|r| r.min((b - a) / 2.).min(self.height - most).max(0.));
        Seat { a, b, flush, corners, radii, fillets: hollow.map(|f| f.min(most)) }
    }
}

fn mix(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

impl Bend {
    fn split(self, t: f64) -> [Self; 2] {
        let [a, b, c, d] = self.p;
        let (ab, bc, cd) = (mix(a, b, t), mix(b, c, t), mix(c, d, t));
        let (abc, bcd) = (mix(ab, bc, t), mix(bc, cd, t));
        let m = mix(abc, bcd, t);
        [[a, ab, abc, m], [m, bcd, cd, d]].map(|p| Self { p, flat: self.flat })
    }
    fn forth(&self, out: &mut Vec<PathElement>) {
        if !self.flat {
            out.push(PathElement::Cubic(self.p[1], self.p[2], self.p[3]));
        }
    }
    fn back(&self, out: &mut Vec<PathElement>) {
        if !self.flat {
            out.push(PathElement::Cubic(self.p[2], self.p[1], self.p[0]));
        }
    }
}

impl Outline {
    pub fn new(r: Rect, radii: Radii, tab: Option<&Tab>) -> Self {
        let radii = radii.map(|r| r.max(0.));
        let [tl, tr, br, bl] = radii;
        let (right, foot) = (r.right(), r.bottom());
        let mut out = Self { corners: vec![], sides: vec![] };
        let Some(tab) = tab.filter(|t| t.ends[1] > t.ends[0] && t.height > 0.) else {
            out.turn(r.x, r.y, tl, TOP);
            out.turn(right, r.y, tr, RIGHT);
            out.turn(right, foot, br, BOTTOM);
            out.turn(r.x, foot, bl, LEFT);
            return out.fitted();
        };
        let s = tab.seat(r, radii);
        if tab.foot {
            let end = foot + tab.height;
            out.turn(r.x, r.y, tl, TOP);
            out.turn(right, r.y, tr, RIGHT);
            if !s.flush[1] {
                out.turn(right, foot, s.corners[1], BOTTOM);
                out.hollow(s.b, foot, s.fillets[1], BOTTOM);
            }
            out.turn(s.b, end, s.radii[1], BOTTOM);
            out.turn(s.a, end, s.radii[0], if s.flush[0] { LEFT } else { BOTTOM });
            if !s.flush[0] {
                out.hollow(s.a, foot, s.fillets[0], BOTTOM);
                out.turn(r.x, foot, s.corners[0], LEFT);
            }
        } else {
            let end = r.y - tab.height;
            if !s.flush[0] {
                out.turn(r.x, r.y, s.corners[0], TOP);
                out.hollow(s.a, r.y, s.fillets[0], TOP);
            }
            out.turn(s.a, end, s.radii[0], TOP);
            out.turn(s.b, end, s.radii[1], if s.flush[1] { RIGHT } else { TOP });
            if !s.flush[1] {
                out.hollow(s.b, r.y, s.fillets[1], TOP);
                out.turn(right, r.y, s.corners[1], RIGHT);
            }
            out.turn(right, foot, br, BOTTOM);
            out.turn(r.x, foot, bl, LEFT);
        }
        out.fitted()
    }

    /// The part of a box and its tab that is the tab, closed along the edge
    /// of the box.
    pub fn of_tab(r: Rect, radii: Radii, tab: &Tab) -> Self {
        let s = tab.seat(r, radii.map(|r| r.max(0.)));
        let mut out = Self { corners: vec![], sides: vec![] };
        let edge = if tab.foot { r.bottom() } else { r.y };
        let [left, right] = [0, 1].map(|i| if s.flush[i] { 0. } else { s.fillets[i] });
        if tab.foot {
            let end = edge + tab.height;
            if right > 0. {
                out.turn(s.b + right, edge, 0., BOTTOM);
                out.hollow(s.b, edge, right, RIGHT);
            } else {
                out.turn(s.b, edge, 0., RIGHT);
            }
            out.turn(s.b, end, s.radii[1], BOTTOM);
            out.turn(s.a, end, s.radii[0], LEFT);
            if left > 0. {
                out.hollow(s.a, edge, left, BOTTOM);
                out.turn(s.a - left, edge, 0., TOP);
            } else {
                out.turn(s.a, edge, 0., TOP);
            }
        } else {
            let end = edge - tab.height;
            if left > 0. {
                out.turn(s.a - left, edge, 0., TOP);
                out.hollow(s.a, edge, left, LEFT);
            } else {
                out.turn(s.a, edge, 0., LEFT);
            }
            out.turn(s.a, end, s.radii[0], TOP);
            out.turn(s.b, end, s.radii[1], RIGHT);
            if right > 0. {
                out.hollow(s.b, edge, right, TOP);
                out.turn(s.b + right, edge, 0., BOTTOM);
            } else {
                out.turn(s.b, edge, 0., BOTTOM);
            }
        }
        out.fitted()
    }

    fn turn(&mut self, x: f64, y: f64, radius: f64, side: usize) {
        self.corners.push(Corner { at: Point::new(x, y), radius, hollow: false });
        self.sides.push(side);
    }
    fn hollow(&mut self, x: f64, y: f64, radius: f64, side: usize) {
        self.corners.push(Corner { at: Point::new(x, y), radius, hollow: true });
        self.sides.push(side);
    }

    fn before(&self, i: usize) -> usize {
        (i + self.corners.len() - 1) % self.corners.len()
    }
    fn after(&self, i: usize) -> usize {
        (i + 1) % self.corners.len()
    }

    /// Two corners never take more than the edge between them.
    fn fitted(mut self) -> Self {
        let length = |i: usize| {
            let (p, q) = (self.corners[i].at, self.corners[self.after(i)].at);
            (q.x - p.x).abs() + (q.y - p.y).abs()
        };
        let radii: Vec<f64> = (0..self.corners.len())
            .map(|i| {
                let (r, before, after) = (self.corners[i].radius, self.before(i), self.after(i));
                if r <= 0. {
                    return 0.;
                }
                let share = |edge: usize, other: usize| length(edge) / (r + self.corners[other].radius);
                r * share(before, before).min(share(i, after)).min(1.)
            })
            .collect();
        self.corners.iter_mut().zip(radii).for_each(|(c, r)| c.radius = r);
        self
    }

    /// The radius at a corner of the box, zero when a tab stands there.
    pub fn radius(&self, x: f64, y: f64) -> f64 {
        self.corners.iter().find(|c| c.at.x == x && c.at.y == y).map_or(0., |c| c.radius)
    }

    fn heading(&self, i: usize) -> Point {
        let (p, q) = (self.corners[i].at, self.corners[self.after(i)].at);
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let l = dx.hypot(dy);
        let l = if l == 0. { 1. } else { l };
        Point::new(dx / l, dy / l)
    }

    /// The curve at a corner once each side is moved in.
    fn bend(&self, i: usize, inset: [f64; 4]) -> Bend {
        let c = self.corners[i];
        let into = self.before(i);
        let (from, to) = (inset[self.sides[into]], inset[self.sides[i]]);
        let (a, b) = (self.heading(into), self.heading(i));
        let k = Point::new(c.at.x - a.y * from - b.y * to, c.at.y + a.x * from + b.x * to);
        let radius = |width: f64| match (c.radius > 0., c.hollow) {
            (false, _) => 0.,
            (_, true) => c.radius + width,
            _ => (c.radius - width).max(0.),
        };
        let (ra, rb) = (radius(to), radius(from));
        let start = Point::new(k.x - a.x * ra, k.y - a.y * ra);
        let end = Point::new(k.x + b.x * rb, k.y + b.y * rb);
        Bend { p: [start, mix(start, k, KAPPA), mix(end, k, KAPPA), end], flat: ra <= 0. && rb <= 0. }
    }

    /// The closed outline, with each side moved in.
    pub fn path(&self, inset: [f64; 4]) -> Vec<PathElement> {
        let n = self.corners.len();
        let mut out = vec![PathElement::Move(self.bend(0, inset).p[3])];
        for i in 1..=n {
            let bend = self.bend(i % n, inset);
            out.push(PathElement::Line(bend.p[0]));
            bend.forth(&mut out);
        }
        out.push(PathElement::Close);
        out
    }

    /// The border of each side, split at the corners where two widths meet.
    fn pieces(&self, widths: [f64; 4]) -> [Vec<PathElement>; 4] {
        let n = self.corners.len();
        let bends = |inset| (0..n).map(|i| self.bend(i, inset)).collect::<Vec<_>>();
        let (outer, inner) = (bends([0.; 4]), bends(widths));
        let cut = |list: &[Bend], i: usize| {
            let (a, b) = (widths[self.sides[self.before(i)]], widths[self.sides[i]]);
            list[i].split(if a + b > 0. { a / (a + b) } else { 0.5 })
        };
        let mut out: [Vec<PathElement>; 4] = Default::default();
        for s in (0..n).filter(|&i| self.sides[self.before(i)] != self.sides[i]) {
            let side = self.sides[s];
            if widths[side] <= 0. {
                continue;
            }
            let mut last = s;
            while self.sides[self.after(last)] == side && self.after(last) != s {
                last = self.after(last);
            }
            let end = self.after(last);
            let path = &mut out[side];
            let ([_, start], [stop, _]) = (cut(&outer, s), cut(&outer, end));
            path.push(PathElement::Move(start.p[0]));
            start.forth(path);
            let mut i = self.after(s);
            while i != end {
                path.push(PathElement::Line(outer[i].p[0]));
                outer[i].forth(path);
                i = self.after(i);
            }
            path.push(PathElement::Line(stop.p[0]));
            stop.forth(path);
            // Back along the inner edge.
            let ([stop, _], [_, start]) = (cut(&inner, end), cut(&inner, s));
            path.push(PathElement::Line(stop.p[3]));
            stop.back(path);
            let mut i = self.before(end);
            while i != s {
                path.push(PathElement::Line(inner[i].p[3]));
                inner[i].back(path);
                i = self.before(i);
            }
            path.push(PathElement::Line(start.p[3]));
            start.back(path);
            path.push(PathElement::Close);
        }
        out
    }

    /// What is painted: the fill, then the border inside it. A single ring
    /// goes round when the four sides have one colour. A border that leaves
    /// no room fills the whole shape.
    pub fn shapes(&self, fill: impl FnOnce(Rect) -> Option<Ink>, borders: Borders) -> Vec<Shape> {
        let borders = borders.map(|b| b.filter(|(c, w)| c.a != 0 && *w > 0.));
        let widths = borders.map(|b| b.map_or(0., |(_, w)| w));
        let outer = self.path([0.; 4]);
        let bounds = super::outline::hull(&outer).unwrap_or_default();
        if let Some((color, _)) = borders.iter().flatten().next()
            && (widths[LEFT] + widths[RIGHT] >= bounds.width || widths[TOP] + widths[BOTTOM] >= bounds.height)
        {
            return vec![Shape::filled(outer, Ink::Solid(*color), Winding::NonZero)];
        }
        let mut out = vec![];
        if let Some(ink) = fill(bounds) {
            out.push(Shape::filled(outer.clone(), ink, Winding::NonZero));
        }
        let mut colors: Vec<Color> = vec![];
        for (color, _) in borders.iter().flatten() {
            if !colors.contains(color) {
                colors.push(*color);
            }
        }
        if let ([color], true) = (&colors[..], borders.iter().all(Option::is_some)) {
            let mut ring = outer;
            ring.extend(self.path(widths));
            out.push(Shape::filled(ring, Ink::Solid(*color), Winding::EvenOdd));
        } else if !colors.is_empty() {
            let pieces = self.pieces(widths);
            for color in colors {
                let own = (0..4).filter(|&s| borders[s].is_some_and(|(c, _)| c == color));
                let path: Vec<_> = own.flat_map(|s| pieces[s].iter().copied()).collect();
                if !path.is_empty() {
                    out.push(Shape::filled(path, Ink::Solid(color), Winding::NonZero));
                }
            }
        }
        out
    }
}

/// A strip along one side of a box, cut by its round corners.
pub(crate) fn strip(r: Rect, radii: Radii, side: usize, width: f64) -> Vec<PathElement> {
    // Along the side from its first corner, and from it into the box.
    let (length, corners) = match side {
        TOP => (r.width, [radii[0], radii[1]]),
        RIGHT => (r.height, [radii[1], radii[2]]),
        BOTTOM => (r.width, [radii[2], radii[3]]),
        _ => (r.height, [radii[3], radii[0]]),
    };
    let place = |u: f64, v: f64| match side {
        TOP => Point::new(r.x + u, r.y + v),
        RIGHT => Point::new(r.right() - v, r.y + u),
        BOTTOM => Point::new(r.right() - u, r.bottom() - v),
        _ => Point::new(r.x + v, r.bottom() - u),
    };
    // The part of a corner that is inside the strip, from its depth out.
    let corner = |radius: f64, flip: bool| {
        let near = radius * (1. - KAPPA);
        let p = [(0., radius), (0., near), (near, 0.), (radius, 0.)];
        let bend = Bend { p: p.map(|(u, v)| Point::new(u, v)), flat: radius <= 0. };
        let (mut low, mut high) = (0., 1.);
        if radius > width {
            for _ in 0..50 {
                let t = (low + high) / 2.;
                if bend.split(t)[0].p[3].y > width { low = t } else { high = t }
            }
        }
        let part = if radius > width { bend.split(high)[1] } else { bend };
        Bend { p: part.p.map(|q| place(if flip { length - q.x } else { q.x }, q.y)), ..part }
    };
    let mut out = vec![];
    let (first, last) = (corner(corners[0], false), corner(corners[1], true));
    if corners[0] < width {
        out.extend([PathElement::Move(place(0., width)), PathElement::Line(first.p[0])]);
    } else {
        out.push(PathElement::Move(first.p[0]));
    }
    first.forth(&mut out);
    out.push(PathElement::Line(last.p[3]));
    last.back(&mut out);
    if corners[1] < width {
        out.push(PathElement::Line(place(length, width)));
    }
    out.push(PathElement::Close);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::outline::hull;

    const BOX: Rect = Rect { x: 10., y: 20., width: 100., height: 60. };

    #[test]
    fn large_corners_share_the_edge_between_them() {
        let o = Outline::new(BOX, [50., 10., 50., 10.], None);
        assert_eq!(
            [o.radius(10., 20.), o.radius(110., 20.), o.radius(110., 80.), o.radius(10., 80.)],
            [50., 10., 50., 10.]
        );
        let o = Outline::new(BOX, [60., 60., 60., 60.], None);
        assert!((o.radius(10., 20.) - 30.).abs() < 1e-9);
    }

    #[test]
    fn a_joined_tab_is_part_of_the_outline() {
        let tab = Tab { foot: false, ends: [30., 60.], height: 12., radii: [2., 2.], fillet: 3. };
        let whole = hull(&Outline::new(BOX, [4.; 4], Some(&tab)).path([0.; 4])).unwrap();
        assert_eq!(whole, Rect::new(10., 8., 100., 72.));
        let own = hull(&Outline::of_tab(BOX, [4.; 4], &tab).path([0.; 4])).unwrap();
        assert_eq!(own, Rect::new(27., 8., 36., 12.));
        // At the end of the box it leaves no corner there.
        let flush = Tab { ends: [10., 60.], ..tab };
        assert_eq!(Outline::new(BOX, [4.; 4], Some(&flush)).radius(10., 20.), 0.);
    }

    #[test]
    fn a_strip_stays_inside_the_corners_of_its_box() {
        for (side, area) in [
            (TOP, Rect::new(10., 20., 100., 5.)),
            (RIGHT, Rect::new(105., 20., 5., 60.)),
            (BOTTOM, Rect::new(10., 75., 100., 5.)),
            (LEFT, Rect::new(10., 20., 5., 60.)),
        ] {
            assert_eq!(hull(&strip(BOX, [0.; 4], side, 5.)).unwrap(), area);
            let round = hull(&strip(BOX, [20.; 4], side, 5.)).unwrap();
            assert!(round.width < area.width || round.height < area.height, "{side}");
        }
    }

    #[test]
    fn a_border_without_room_fills_the_box() {
        let shapes = Outline::new(BOX, [0.; 4], None).shapes(|_| None, [Some((Color::BLACK, 40.)); 4]);
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].winding, Winding::NonZero);
    }
}
