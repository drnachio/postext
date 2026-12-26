//! Letters as rows of dots. The ink of the shaped glyphs is laid on a grid
//! of twelve cells to a dot spacing and its edge is followed. Each point of
//! the edge moves onto the middle of the stroke, and the dots are set along
//! each edge, the longest first, unless one stands closer than
//! [REJECT] spacings. The two edges of a stroke meet on its middle, so that
//! it gets one row whatever its weight. An edge too short for two dots is a
//! mark of its own, with one dot.
use crate::{Color, FontLibrary, GlyphCache, Line, PathElement, Point, Result, paragraph::pen::Dotted};
use std::collections::HashMap;

const PITCH: f64 = 12.;
const REJECT: f64 = 0.8;
/// The largest grid, either way.
const SIDE: f64 = 8192.;

/// The dots of a line from its aligned origin, by colour.
pub(crate) fn trace(line: &Line, fonts: &FontLibrary, spacing: f64) -> Result<Vec<Dotted>> {
    let mut cache = GlyphCache::new(fonts, 1 << 18);
    let mut inks: Vec<(Color, Vec<[Point; 2]>)> = vec![];
    for run in line.runs.iter().filter(|r| r.chip.is_none() && r.equation.is_none() && !r.is_leader()) {
        let Some(face) = fonts.get(run.font) else { continue };
        let edges = match inks.iter().position(|(c, _)| *c == run.color) {
            Some(n) => &mut inks[n].1,
            None => {
                inks.push((run.color, vec![]));
                &mut inks.last_mut().expect("just added").1
            }
        };
        for glyph in &line.glyphs[run.glyphs.clone()] {
            let map = run.placement(glyph, face.metrics().units_per_em);
            flatten(&cache.outline(run.font, glyph.id)?, |p| map.apply(p), spacing / PITCH, edges);
        }
    }
    Ok(inks
        .into_iter()
        .map(|(color, edges)| {
            let path = along(&edges, spacing)
                .into_iter()
                .flat_map(|p| [PathElement::Move(p), PathElement::Line(Point::new(p.x + 0.01, p.y))])
                .collect();
            Dotted { color, path }
        })
        .filter(|d: &Dotted| !d.path.is_empty())
        .collect())
}

/// Straight pieces of an outline, no longer than about a cell on a curve.
fn flatten(path: &[PathElement], map: impl Fn(Point) -> Point, cell: f64, out: &mut Vec<[Point; 2]>) {
    let (mut start, mut at) = (Point::ZERO, Point::ZERO);
    let mut curve = |from: Point, length: f64, point: &dyn Fn(f64) -> Point| {
        let n = (length / cell).ceil().clamp(1., 64.) as usize;
        let mut last = from;
        for i in 1..=n {
            let next = point(i as f64 / n as f64);
            out.push([last, next]);
            last = next;
        }
    };
    let far = |a: Point, b: Point| (b.x - a.x).hypot(b.y - a.y);
    for part in path {
        match *part {
            PathElement::Move(p) => {
                let p = map(p);
                if at != start {
                    curve(at, 0., &|_| start);
                }
                (start, at) = (p, p);
            }
            PathElement::Line(p) => {
                let p = map(p);
                curve(at, 0., &|_| p);
                at = p;
            }
            PathElement::Quad(c, p) => {
                let (a, c, p) = (at, map(c), map(p));
                curve(a, far(a, c) + far(c, p), &|t| {
                    let u = 1. - t;
                    let mix = |a: f64, c: f64, p: f64| u * u * a + 2. * u * t * c + t * t * p;
                    Point::new(mix(a.x, c.x, p.x), mix(a.y, c.y, p.y))
                });
                at = p;
            }
            PathElement::Cubic(c, d, p) => {
                let (a, c, d, p) = (at, map(c), map(d), map(p));
                curve(a, far(a, c) + far(c, d) + far(d, p), &|t| {
                    let u = 1. - t;
                    let mix = |a: f64, c: f64, d: f64, p: f64| {
                        u * u * u * a + 3. * u * u * t * c + 3. * u * t * t * d + t * t * t * p
                    };
                    Point::new(mix(a.x, c.x, d.x, p.x), mix(a.y, c.y, d.y, p.y))
                });
                at = p;
            }
            PathElement::Close => {
                if at != start {
                    curve(at, 0., &|_| start);
                }
                at = start;
            }
        }
    }
    if at != start {
        curve(at, 0., &|_| start);
    }
}

fn along(edges: &[[Point; 2]], spacing: f64) -> Vec<Point> {
    let Some(first) = edges.first() else { return vec![] };
    let (mut low, mut high) = (first[0], first[0]);
    for p in edges.iter().flatten() {
        low = Point::new(low.x.min(p.x), low.y.min(p.y));
        high = Point::new(high.x.max(p.x), high.y.max(p.y));
    }
    let (w, h) = (high.x - low.x + 2. * spacing, high.y - low.y + 2. * spacing);
    let scale = (PITCH / spacing).min(SIDE / w).min(SIDE / h);
    if !(scale.is_finite() && scale > 0.) {
        return vec![];
    }
    let origin = Point::new(low.x - spacing, low.y - spacing);
    let mut ink = Ink::new((w * scale).ceil().max(1.) as usize, (h * scale).ceil().max(1.) as usize);
    let on = |p: Point| Point::new((p.x - origin.x) * scale, (p.y - origin.y) * scale);
    for &[a, b] in edges {
        ink.edge(on(a), on(b));
    }
    ink.fill();
    // The middle of a cell is half a cell from its corner.
    let back = |p: Point| Point::new((p.x + 0.5) / scale + origin.x, (p.y + 0.5) / scale + origin.y);
    ink.dots(spacing * scale).into_iter().map(back).collect()
}

/// Coverage of each cell, from the signed areas beside the edges.
struct Ink {
    width: usize,
    height: usize,
    cells: Vec<f32>,
}
impl Ink {
    fn new(width: usize, height: usize) -> Self {
        // One cell over, for what an edge leaves to its right.
        Self { width, height, cells: vec![0.; (width + 1) * height] }
    }
    fn edge(&mut self, a: Point, b: Point) {
        if a.y == b.y {
            return;
        }
        let (way, a, b) = if a.y < b.y { (1., a, b) } else { (-1., b, a) };
        let slope = (b.x - a.x) / (b.y - a.y);
        let mut x = a.x;
        for row in a.y.max(0.) as usize..(b.y.ceil() as usize).min(self.height) {
            let depth = (row as f64 + 1.).min(b.y) - (row as f64).max(a.y);
            let next = x + slope * depth;
            let (from, to) = if x < next { (x, next) } else { (next, x) };
            x = next;
            let area = way * depth;
            let start = from.floor();
            let cells = &mut self.cells[row * (self.width + 1)..][..self.width + 1];
            let i = (start.max(0.) as usize).min(self.width);
            let mut add = |i: usize, v: f64| cells[i.min(self.width)] += v as f32;
            if to <= start + 1. {
                let middle = (from + to) / 2. - start;
                add(i, area * (1. - middle));
                add(i + 1, area * middle);
                continue;
            }
            let share = area / (to - from);
            // The area to the right of the edge up to each cell.
            let mut before = 0.;
            for k in 0..=(to.ceil() - start) as usize {
                let end = start + k as f64 + 1.;
                let lap = |x: f64| (x - from).max(0.).powi(2) - (x - to).max(0.).powi(2);
                let total = share * (lap(end) - lap(end - 1.)) / 2.;
                add(i + k, total - before);
                before = total;
            }
        }
    }
    fn fill(&mut self) {
        for row in self.cells.chunks_mut(self.width + 1) {
            let mut sum = 0.;
            for v in row {
                sum += *v;
                *v = sum.abs().min(1.);
            }
        }
    }
    fn cell(&self, x: isize, y: isize) -> f64 {
        let inside = x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height;
        if inside { f64::from(self.cells[y as usize * (self.width + 1) + x as usize]) } else { 0. }
    }
    /// Coverage between the middles of the cells.
    fn at(&self, x: f64, y: f64) -> f64 {
        let (right, foot) = (self.width as f64 - 1., self.height as f64 - 1.);
        if x < 0. || y < 0. || x > right || y > foot {
            return 0.;
        }
        let (a, b) = (x.floor(), y.floor());
        let (fx, fy) = (x - a, y - b);
        let v = |i: f64, j: f64| self.cell(i.min(right) as isize, j.min(foot) as isize);
        (v(a, b) * (1. - fx) + v(a + 1., b) * fx) * (1. - fy) + (v(a, b + 1.) * (1. - fx) + v(a + 1., b + 1.) * fx) * fy
    }
    /// The closed edges of the ink at half coverage, its border blank.
    fn contours(&self) -> Vec<Vec<Point>> {
        const LEVEL: f64 = 0.5;
        // An edge of the cell from one middle to the next: its origin, and
        // whether it goes down.
        type Key = (isize, isize, bool);
        let mut next: HashMap<Key, (Key, Point)> = HashMap::new();
        let mut keys: Vec<Key> = vec![];
        for y in -1..self.height as isize {
            for x in -1..self.width as isize {
                let [a, b, c, d] = [self.cell(x, y), self.cell(x + 1, y), self.cell(x + 1, y + 1), self.cell(x, y + 1)];
                let bit = |v: f64, n: u8| if v >= LEVEL { n } else { 0 };
                let code = bit(a, 8) | bit(b, 4) | bit(c, 2) | bit(d, 1);
                if code == 0 || code == 15 {
                    continue;
                }
                let part = |v: f64, w: f64| if v == w { 0.5 } else { (LEVEL - v) / (w - v) };
                let (fx, fy) = (x as f64, y as f64);
                let top = ((x, y, false), Point::new(fx + part(a, b), fy));
                let right = ((x + 1, y, true), Point::new(fx + 1., fy + part(b, c)));
                let bottom = ((x, y + 1, false), Point::new(fx + part(d, c), fy + 1.));
                let left = ((x, y, true), Point::new(fx, fy + part(a, d)));
                let mut link = |from: (Key, Point), to: (Key, Point)| {
                    next.insert(from.0, (to.0, from.1));
                    keys.push(from.0);
                };
                // Two opposite corners of ink meet through the middle or not.
                let joined = (a + b + c + d) / 4. >= LEVEL;
                match code {
                    1 => link(left, bottom),
                    2 => link(bottom, right),
                    3 => link(left, right),
                    4 => link(right, top),
                    5 if joined => {
                        link(left, top);
                        link(right, bottom);
                    }
                    5 => {
                        link(left, bottom);
                        link(right, top);
                    }
                    6 => link(bottom, top),
                    7 => link(left, top),
                    8 => link(top, left),
                    9 => link(top, bottom),
                    10 if joined => {
                        link(top, right);
                        link(bottom, left);
                    }
                    10 => {
                        link(top, left);
                        link(bottom, right);
                    }
                    11 => link(top, right),
                    12 => link(right, left),
                    13 => link(right, bottom),
                    _ => link(bottom, left),
                }
            }
        }
        let mut out = vec![];
        for start in keys {
            let (mut key, mut ring) = (start, vec![]);
            while let Some((to, p)) = next.remove(&key) {
                ring.push(p);
                key = to;
            }
            if ring.len() >= 3 {
                out.push(ring);
            }
        }
        out
    }
    fn dots(&self, pitch: f64) -> Vec<Point> {
        let length = |ring: &[Point]| -> f64 {
            ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum()
        };
        let mut rings: Vec<_> = self.contours().into_iter().map(|r| (length(&r), r)).collect();
        rings.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut set = Set { pitch, dots: vec![], near: HashMap::new() };
        for (length, ring) in rings {
            if length < 2. * pitch {
                // Too small for a row: one dot in its middle, if that is ink.
                let n = ring.len() as f64;
                let middle =
                    Point::new(ring.iter().map(|p| p.x).sum::<f64>() / n, ring.iter().map(|p| p.y).sum::<f64>() / n);
                if self.at(middle.x, middle.y) >= 0.5 {
                    set.put(middle, 0.5 * pitch);
                }
                continue;
            }
            let step = length / (length / pitch).round().max(1.);
            let (mut target, mut walked) = (0., 0.);
            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let long = (b.x - a.x).hypot(b.y - a.y);
                if long == 0. {
                    continue;
                }
                while target <= walked + long && target < length - 1e-6 {
                    let t = (target - walked) / long;
                    let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    // Across the edge, towards the ink.
                    let (mut nx, mut ny) = (-(b.y - a.y) / long, (b.x - a.x) / long);
                    if self.at(p.x + nx, p.y + ny) < self.at(p.x - nx, p.y - ny) {
                        (nx, ny) = (-nx, -ny);
                    }
                    let mut depth = 0.;
                    while depth < 3. * pitch && self.at(p.x + nx * (depth + 0.5), p.y + ny * (depth + 0.5)) >= 0.5 {
                        depth += 0.5;
                    }
                    set.put(Point::new(p.x + nx * depth / 2., p.y + ny * depth / 2.), REJECT * pitch);
                    target += step;
                }
                walked += long;
            }
        }
        set.dots
    }
}

/// The dots already laid, by the square of one spacing that they are in.
struct Set {
    pitch: f64,
    dots: Vec<Point>,
    near: HashMap<(i64, i64), Vec<Point>>,
}
impl Set {
    fn put(&mut self, p: Point, room: f64) {
        let (x, y) = ((p.x / self.pitch).floor() as i64, (p.y / self.pitch).floor() as i64);
        let taken = (-1..=1)
            .flat_map(|j| (-1..=1).map(move |i| (x + i, y + j)))
            .any(|k| self.near.get(&k).is_some_and(|l| l.iter().any(|q| (q.x - p.x).hypot(q.y - p.y) < room)));
        if !taken {
            self.dots.push(p);
            self.near.entry((x, y)).or_default().push(p);
        }
    }
}
