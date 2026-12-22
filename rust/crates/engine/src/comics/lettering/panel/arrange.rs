//! Ordered alternatives for individual or joined pieces. Transform
//! the samples of effects without distorting their source contours.
use super::{
    super::{
        Body, angle,
        placement::{Contour, Variant},
    },
    JoinMode,
    piece::Piece,
};
use crate::{
    Error, Point, Rect, Result,
    comics::{Role, point_in_polygon, polygon_bounds},
};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Turn {
    pub rotate: f64,
    pub skew: f64,
    cos: f64,
    sin: f64,
    tan: f64,
}

impl Turn {
    pub fn new(piece: &Piece<'_>) -> Result<Self> {
        if piece.item.role != Role::Sound {
            return Ok(Self::default());
        }
        let options = &piece.item.options;
        let rotate = options.rotate.unwrap_or(piece.style.rotate);
        let skew = options.skew.unwrap_or(piece.style.skew).clamp(-60., 60.);
        let rad = rotate * std::f64::consts::PI / 180.;
        if !rad.is_finite() || rad.abs() > 824_000. || !skew.is_finite() {
            return Err(Error::Layout("invalid sound effect transform".into()));
        }
        Ok(Self {
            rotate,
            skew,
            cos: angle::cos(rad),
            sin: angle::sin(rad),
            tan: angle::skew_tan(skew * std::f64::consts::PI / 180.),
        })
    }
    fn turned(&self) -> bool {
        self.rotate != 0. || self.skew != 0.
    }
    fn apply(&self, p: Point, c: Point) -> Point {
        if !self.turned() {
            return p;
        }
        let dx = p.x - c.x - self.tan * (p.y - c.y);
        let dy = p.y - c.y;
        Point::new(c.x + dx * self.cos - dy * self.sin, c.y + dx * self.sin + dy * self.cos)
    }
}

pub(super) struct Parts {
    pub indices: Vec<usize>,
    pub shifts: Vec<Point>,
}

fn moved(body: &Body, shift: Point) -> Contour<'static> {
    let translate = |points: &[Point]| points.iter().map(|&p| p + shift).collect::<Vec<_>>();
    Contour {
        hull: translate(body.hull()).into(),
        core: translate(body.core()).into(),
        center: body.center() + shift,
        bounds: body.bounds().translate(shift),
    }
}

fn samples(b: &Contour<'_>, turn: Turn, rim: &mut Vec<Point>, inside: &mut Vec<Point>) {
    let rotate = |&p: &Point| turn.apply(p, b.center);
    rim.extend(b.hull.iter().step_by((b.hull.len() / 36).max(1)).map(rotate));
    inside.extend(b.core.iter().step_by((b.core.len() / 24).max(1)).map(rotate));
    let r = b.bounds;
    for y in 1..6 {
        for x in 1..6 {
            let p = Point::new(r.x + (x as f64 / 6.) * r.width, r.y + (y as f64 / 6.) * r.height);
            if point_in_polygon(&b.core, p) {
                inside.push(turn.apply(p, b.center))
            }
        }
    }
}

pub(super) fn arrangements(single: bool, vertical: bool, spare: bool) -> &'static [(bool, f64)] {
    match (single, vertical, spare) {
        (true, ..) => &[(false, 0.)],
        (_, true, false) => &[(true, 0.18), (true, 0.45), (true, -0.1), (false, 0.)],
        (_, false, false) => &[(false, 0.28), (false, 0.), (false, -0.28), (true, 1.)],
        (_, true, true) => &[(true, 0.18), (false, 0.)],
        (_, false, true) => &[(false, 0.), (false, 0.12)],
    }
}

fn next_center(
    prev: &Contour<'_>,
    r: Rect,
    piece: &Piece<'_>,
    vertical: bool,
    forward: f64,
    (side, lean): (bool, f64),
) -> Point {
    let b = prev.bounds;
    let c = prev.center;
    let overlap = if piece.join == JoinMode::Butt {
        0.2 * if side { b.width.min(r.width) } else { b.height.min(r.height) }
    } else {
        -0.9 * piece.style.size
    };
    match (vertical, side) {
        (false, false) => {
            Point::new(c.x + forward * lean * b.width.min(r.width) * 1.4, b.bottom() - overlap + r.height / 2.)
        }
        (false, true) => Point::new(
            c.x + forward * lean * (b.width / 2. + r.width / 2. - overlap),
            c.y + 0.45 * b.height.min(r.height),
        ),
        (true, true) => Point::new(b.x + overlap - r.width / 2., c.y + lean * b.height.min(r.height)),
        (true, false) => Point::new(c.x, b.bottom() - overlap + r.height / 2.),
    }
}

pub(super) fn build(
    group: &[Piece<'_>],
    indices: &[usize],
    arrangement: (bool, f64),
    reshaped: bool,
    turn: Turn,
    strict: bool,
    forward: f64,
) -> (Variant<'static>, Parts) {
    let vertical = group[0].vertical;
    let mut bodies = Vec::with_capacity(group.len());
    let mut shifts = Vec::with_capacity(group.len());
    let mut rim = Vec::with_capacity(group.len() * 40);
    let mut inside = Vec::with_capacity(group.len() * 49);
    let mut worse = 0.;
    let mut cuts = 0;
    for (p, &index) in group.iter().zip(indices) {
        let s = &p.shapes[index];
        let first = &p.shapes[0].text.choice;
        let b = &s.body;
        let shift = if let Some(prev) = bodies.last() {
            next_center(prev, b.bounds(), p, vertical, forward, arrangement) - b.center()
        } else {
            Point::new(-b.center().x, -b.center().y)
        };
        let body = moved(b, shift);
        samples(&body, turn, &mut rim, &mut inside);
        shifts.push(shift);
        bodies.push(body);
        worse += (s.text.choice.break_cost - first.break_cost).max(0.);
        cuts += s.text.choice.word_cuts.saturating_sub(first.word_cuts);
    }
    let back = if group.len() > 1 && !vertical && arrangement.1 < 0. { 2.5 } else { 0. };
    let cost = back + 0.8 * worse + if strict { 12. * cuts as f64 } else { 0. };
    (
        Variant {
            bodies,
            bounds: polygon_bounds(&rim),
            samples: inside.into(),
            rim: rim.into(),
            turned: turn.turned(),
            reshaped,
            cost,
        },
        Parts { indices: indices.to_vec(), shifts },
    )
}
