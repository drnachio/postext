//! Candidate lists live for one search. Pinned and fixed alternatives
//! use small ordered lists with additional preference costs.
use super::{Contest, OriginBuilder, Position, Scene, Unit, Variant, segments::overlaps};
use crate::{Error, Point, Rect, Result, comics::Role};
use std::ops::Range;

const MAX_ORIGINS: usize = 262_144;
#[derive(Clone, Copy)]
pub(super) struct Candidate {
    pub at: Point,
    pub extra: f64,
}

pub(super) struct Pool {
    offsets: Vec<usize>,
    spans: Vec<Option<Range<usize>>>,
    pub points: Vec<Candidate>,
    builder: OriginBuilder,
}

impl Pool {
    pub fn new(c: &Contest<'_>) -> Result<Self> {
        let mut offsets = Vec::with_capacity(c.units.len());
        let mut n = 0usize;
        for u in c.units {
            offsets.push(n);
            n = n.saturating_add(u.variants.len());
            if n > MAX_ORIGINS {
                return Err(Error::Limit("lettering shape alternatives"));
            }
        }
        Ok(Self { offsets, spans: vec![None; n], points: Vec::new(), builder: OriginBuilder::default() })
    }

    pub fn span(&mut self, c: &Contest<'_>, index: usize, vi: usize) -> Result<Range<usize>> {
        let slot = self.offsets[index] + vi;
        if let Some(span) = &self.spans[slot] {
            return Ok(span.clone());
        }
        let u = &c.units[index];
        let v = &u.variants[vi];
        let from = self.points.len();
        if let Some(pin) = u.pin {
            pins(c.scene, u, v, pin, &mut self.points)?;
        } else if let Some(position) = u.position {
            positions(c.scene, v.bounds, position, u.butt, &mut self.points)?;
        } else {
            for &at in self.builder.generate(c.scene, u.spec(c.scene, vi))? {
                push(&mut self.points, at, 0.)?;
            }
        }
        let span = from..self.points.len();
        self.spans[slot] = Some(span.clone());
        Ok(span)
    }
}

fn push(points: &mut Vec<Candidate>, at: Point, extra: f64) -> Result<()> {
    if points.len() >= MAX_ORIGINS {
        return Err(Error::Limit("retained lettering origins"));
    }
    if !at.x.is_finite() || !at.y.is_finite() || !extra.is_finite() {
        return Err(Error::Layout("non-finite lettering origin".into()));
    }
    points.push(Candidate { at, extra });
    Ok(())
}

fn shift(lo: f64, size: f64, min: f64, max: f64) -> f64 {
    if size > max - min {
        (min + max) / 2. - (lo + size / 2.)
    } else if lo < min {
        min - lo
    } else if lo + size > max {
        max - (lo + size)
    } else {
        0.
    }
}

fn pins(scene: &Scene<'_>, u: &Unit<'_>, v: &Variant<'_>, pin: Point, out: &mut Vec<Candidate>) -> Result<()> {
    let b = if v.bodies.len() > 1 { v.bodies[0].bounds } else { v.bounds };
    let p = pin - b.center();
    let r = v.bounds.translate(p);
    let span = if u.role == Role::Sound {
        scene.effect_edge.or(scene.panel.limit).unwrap_or(scene.bounds)
    } else {
        scene.bounds
    };
    let dx = shift(r.x, r.width, span.x, span.right());
    let dy = shift(r.y, r.height, span.y, span.bottom());
    let start = out.len();
    push(out, p, 0.)?;
    if dx != 0. || dy != 0. {
        push(out, p + Point::new(dx, dy), 4.)?
    }
    for i in start..out.len() {
        let q = out[i].at;
        let b = v.bounds.translate(q);
        for &keep in &scene.panel.keep_out {
            if !overlaps(b, keep, 0.) {
                continue;
            }
            let left = keep.x - b.right() - 1.;
            let right = keep.right() - b.x + 1.;
            let sides = if left.abs() <= right.abs() { [left, right] } else { [right, left] };
            for d in sides {
                push(out, Point::new(q.x + d, q.y), 4.)?
            }
        }
    }
    Ok(())
}

impl Position {
    fn across(self) -> Self {
        use Position::*;
        match self {
            TopStart => TopEnd,
            Top | TopEnd => TopStart,
            BottomStart => BottomEnd,
            Bottom | BottomEnd => BottomStart,
        }
    }
    fn flip(self) -> Self {
        use Position::*;
        match self {
            Top => Bottom,
            Bottom => Top,
            TopStart => BottomStart,
            BottomStart => TopStart,
            TopEnd => BottomEnd,
            BottomEnd => TopEnd,
        }
    }
}

fn positions(s: &Scene<'_>, bounds: Rect, position: Position, butt: bool, out: &mut Vec<Candidate>) -> Result<()> {
    let across = position.across();
    let middle = if position.top() { Position::Top } else { Position::Bottom };
    let list = [(position, 0.), (across, 2.), (middle, 3.), (position.flip(), 5.), (across.flip(), 6.)];
    let start = out.len();
    for (i, (side, extra)) in list.into_iter().enumerate() {
        if !list[..i].iter().any(|&(p, _)| p == side) {
            push(out, s.position(bounds, side, butt, None)?, extra)?
        }
    }
    let band = bounds.translate(out[start].at);
    let span = if butt { s.butt_bounds } else { s.bounds };
    let free = span.width - bounds.width;
    if free > 0. {
        for r in s.faces.iter().copied().chain(s.panel.avoid.iter().map(|r| r.bounds)) {
            if r.y > band.bottom() || r.bottom() < band.y {
                continue;
            }
            for x in [r.right() + 1., r.x - bounds.width - 1.] {
                let f = (x - span.x) / free;
                if f > 0. && f < 1. {
                    let at = s.position(bounds, position, butt, Some(f))?;
                    push(out, at, 3.5 + (x - band.x).abs() / span.width)?;
                }
            }
        }
    }
    Ok(())
}
