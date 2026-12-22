//! Candidate costs in deterministic accumulation order. Intersections
//! and coverage are measured in page coordinates. Nothing in this
//! evaluator needs to materialize translated paths or glyphs.
use super::{
    super::geometry::{finite, scale, unit},
    ArtKind, Connector, Contest, Level, Pose, Scene, Score, Target, Term, Terms, Unit, Variant,
    clip::nearest,
    score::Total,
    segments::*,
};
use crate::{
    Error, Point, Rect, Result,
    comics::{Role, point_in_polygon, polygon::length},
};

pub(super) const ORDER_BASE: f64 = 5.;
pub(super) const OTHER_FACE: f64 = 15.;
const BALLOON: f64 = 60.;
const OUTSIDE: f64 = 120.;
const AVOID: f64 = 25.;
const FACE: f64 = 60.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Footprint {
    pub pose: Pose,
    pub bounds: Rect,
    pub tail: Option<Connector>,
}

impl Contest<'_> {
    pub(super) fn placed(&self, pose: Pose) -> Footprint {
        let item = &self.units[pose.unit];
        let bounds = item.variants[pose.variant].bounds.translate(pose.at);
        Footprint { pose, bounds, tail: Connector::for_pose(self.scene, item, pose) }
    }

    pub(super) fn validate(&self, p: Pose) -> Result<()> {
        let v = self.lookup(p.unit, p.variant)?;
        if !finite(p.at) || !v.bounds.translate(p.at).is_valid() {
            return Err(Error::Layout("invalid lettering translation".into()));
        }
        Ok(())
    }

    /// Approximate the tail for intersection and proximity checks.
    pub fn connector(&self, pose: Pose) -> Result<Option<Connector>> {
        self.validate(pose)?;
        Ok(self.placed(pose).tail)
    }

    /// Score a proposed position against an existing layout. Any
    /// previous pose for the same unit is ignored. The optional
    /// breakdown is overwritten on every successful evaluation.
    pub fn score(&self, pose: Pose, layout: &[Pose], detail: Option<&mut Terms>) -> Result<Score> {
        self.validate(pose)?;
        for &p in layout {
            self.validate(p)?
        }
        let others = layout.iter().filter(|p| p.unit != pose.unit).map(|p| self.placed(*p));
        let result = self.evaluate(self.placed(pose), others, [1.], None, detail, None)[0];
        if !result.cost().is_finite() {
            return Err(Error::Layout("invalid lettering cost".into()));
        }
        Ok(result)
    }

    pub(super) fn evaluate<const N: usize>(
        &self,
        here: Footprint,
        others: impl IntoIterator<Item = Footprint>,
        biases: [f64; N],
        cutoffs: Option<[f64; N]>,
        mut detail: Option<&mut Terms>,
        mut candidate: Option<super::cache::Candidate<'_>>,
    ) -> [Score; N] {
        debug_assert!(N == 1 || detail.is_none());
        let item = &self.units[here.pose.unit];
        let shape = &item.variants[here.pose.variant];
        let area = shape.bodies.iter().map(|b| b.bounds.width * b.bounds.height * 0.8).sum();
        let probe = Probe { scene: self.scene, item, shape, here, em: item.em, em2: item.em * item.em, area };
        if let Some(t) = &mut detail {
            **t = Terms::default()
        }
        let mut total = Total { value: Score::default(), detail };
        let prefix = candidate.as_mut().and_then(|c| c.prefix.take());
        if let Some(score) = prefix.as_deref().copied().flatten() {
            total.value = score.into();
        } else {
            if shape.cost != 0. {
                total.add(Term::Arrangement, shape.cost)
            }
            probe.art(&mut total);
            probe.margins(&mut total);
            if let Some(p) = prefix {
                *p = Some(total.value.into())
            }
        }
        // All avoid violations are now known, including absolute strips.
        // Foreign collisions, pair costs and tail preferences can only
        // increase the score. Height and leading-edge terms may be
        // negative, so include them in their original addition order.
        // Keep the entire scan when any bias can still improve.
        let rejected = |total: &mut Total<'_>| {
            let limits = cutoffs?;
            debug_assert!(total.detail.is_none());
            let prefix = total.value;
            let floor = biases.map(|bias| {
                total.value = prefix;
                probe.height(self.first, bias, total);
                total.value
            });
            total.value = prefix;
            floor.iter().zip(limits).all(|(s, limit)| s.cost() >= limit - 1e-9).then_some(floor)
        };
        if let Some(floor) = rejected(&mut total) {
            return floor;
        }
        let mut hard = total.value.hard;
        probe.foreign(&mut total);
        for (index, other) in others.into_iter().enumerate() {
            if total.value.hard > hard
                && let Some(floor) = rejected(&mut total)
            {
                return floor;
            }
            hard = total.value.hard;
            probe.pair(other, &self.units[other.pose.unit], &mut total, candidate.as_mut(), index);
        }
        probe.preferences(&mut total);
        // Only the final two terms depend on the height trial or
        // follow it. Repeat those additions in their original order.
        let common = total.value;
        biases.map(|bias| {
            total.value = common;
            probe.height(self.first, bias, &mut total);
            total.value
        })
    }
}

struct Probe<'a> {
    scene: &'a Scene<'a>,
    item: &'a Unit<'a>,
    shape: &'a Variant<'a>,
    here: Footprint,
    em: f64,
    em2: f64,
    area: f64,
}

fn ellipse(p: Point, r: Rect) -> bool {
    let c = r.center();
    let x = (p.x - c.x) / (r.width / 2.);
    let y = (p.y - c.y) / (r.height / 2.);
    x * x + y * y <= 1.
}

impl Probe<'_> {
    fn coverage(&self, points: &[Point], area: f64, inside: impl Fn(Point) -> bool) -> f64 {
        let n = points.iter().filter(|&&p| inside(p + self.here.pose.at)).count();
        n as f64 / points.len().max(1) as f64 * area
    }
    fn covered(&self, inside: impl Fn(Point) -> bool) -> f64 {
        self.coverage(&self.shape.samples, self.area, inside)
    }
    fn protect(&self, total: &mut Total<'_>, kind: ArtKind, a: f64) {
        if a <= 0. {
            return;
        }
        match kind {
            ArtKind::Face => total.add(Term::Face, FACE * a / self.em2 + FACE),
            _ if self.here.pose.level != Level::Cover => total.add(Term::Avoid, AVOID * a / self.em2 + AVOID),
            ArtKind::Guard => total.add(Term::CoverAvoid, 2. * a / self.em2),
            ArtKind::Avoid => total.add(Term::CoverArt, 6. * a / self.em2),
        }
    }

    fn art(&self, total: &mut Total<'_>) {
        let s = self.scene;
        let b = self.here.bounds;
        for &r in &s.faces {
            if !overlaps(b, r, 0.) {
                continue;
            }
            let close = r.width >= 0.35 * s.bounds.width || r.height >= 0.35 * s.bounds.height;
            let a = self.covered(|p| r.contains(p) && (!close || p.y >= r.center().y || ellipse(p, r)));
            self.protect(total, ArtKind::Face, a);
        }
        for r in &s.panel.avoid {
            if overlaps(b, r.bounds, 0.) {
                self.protect(
                    total,
                    if r.guard { ArtKind::Guard } else { ArtKind::Avoid },
                    self.covered(|p| r.bounds.contains(p)),
                );
            }
        }
        for r in &s.panel.foreign_art {
            if !overlaps(b, r.bounds, 0.) {
                continue;
            }
            let a = self.covered(|p| {
                r.bounds.contains(p)
                    && point_in_polygon(&r.within, p)
                    && !r.under.iter().any(|poly| point_in_polygon(poly, p))
            });
            self.protect(total, r.kind, a);
        }
        for (z, contact) in s.zones() {
            if !overlaps(b, z.bounds, 0.) {
                continue;
            }
            let other = z.owner.is_some() && (contact || z.owner != self.item.speaker);
            let weight = z.weight.unwrap_or(1.) * if other { 4. } else { 1. };
            total.add(
                if other { Term::OtherFigure } else { Term::SoftAvoid },
                weight * 0.035 * self.covered(|p| z.bounds.contains(p)) / self.em2,
            );
        }
        let d = 0.4 * self.em;
        for &p in &s.mouths {
            if p.x >= b.x - d
                && p.x <= b.right() + d
                && p.y >= b.y - d
                && p.y <= b.bottom() + d
                && self.shape.bodies.iter().any(|r| near(p, &r.core, self.here.pose.at, d))
            {
                total.add(Term::Anchor, 30.);
            }
        }
    }

    fn margins(&self, total: &mut Total<'_>) {
        let s = self.scene;
        let item = self.item;
        let panel = s.panel;
        let pinned = item.pin.is_some();
        let effect = item.role == Role::Sound;
        let intended = pinned || (self.here.pose.level != Level::Strict && item.break_border);
        let edge = if !intended {
            panel.limit
        } else if effect {
            s.effect_edge.or(panel.limit)
        } else if pinned || s.bleeds {
            s.edge.or(panel.limit)
        } else {
            panel.limit.or(s.edge)
        };
        let butt = item.butt && item.position.is_some();
        let region = if butt { s.border() } else { s.visible() };
        let over = |p| panel.over.iter().any(|poly| point_in_polygon(poly, p));
        let n = self.shape.rim.len() as f64;
        let (mut out, mut intrude, mut off) = (0., 0., 0.);
        for &q in &*self.shape.rim {
            let p = q + self.here.pose.at;
            if !(point_in_polygon(region, p) || butt && nearest(p, region).1 < 1.) {
                out += 1.;
                if edge.is_some_and(|r| !r.contains(p)) {
                    off += 1.
                } else if panel.neighbours.iter().any(|r| r.contains(p)) {
                    intrude += 1.
                }
            } else if over(p) {
                out += 1.;
                intrude += 1.
            }
        }
        if off > 0. {
            total.add(Term::OffPage, 12. * OUTSIDE * off / n + 200.)
        }
        if intrude > 0. {
            if intended && (effect || item.break_border) {
                total.add(Term::Neighbour, 4. + 8. * intrude / n)
            } else {
                total.add(Term::NeighbourConflict, 4. * OUTSIDE * intrude / n + 40.)
            }
        }
        let b = self.here.bounds;
        if out > 0. {
            if intended {
                let f = out / n;
                total.add(Term::BreakBorder, 3. * f + if !effect && !item.break_border { 6. } else { 0. });
                if !effect && !pinned && (!point_in_polygon(s.live(), b.center()) || over(b.center())) {
                    total.add(Term::Outside, OUTSIDE * f + 10.);
                }
            } else {
                total.add(Term::Outside, OUTSIDE * out / n + 10.)
            }
        }
        for &r in &panel.keep_out {
            if overlaps(b, r, 0.) {
                let width = b.right().min(r.right()) - b.x.max(r.x);
                total.add(Term::Avoid, AVOID * 4. * width / self.em + 4. * AVOID);
            }
        }
    }

    fn foreign(&self, total: &mut Total<'_>) {
        let panel = self.scene.panel;
        let pad = 0.3 * self.em;
        for r in &panel.foreign {
            if !overlaps(self.here.bounds, r.bounds, pad) {
                continue;
            }
            let covered = |p, b: Rect| if r.round { ellipse(p, b) } else { b.contains(p) };
            let mut a = self.covered(|p| covered(p, r.bounds.expand(pad)));
            if a == 0. {
                a = self.coverage(&self.shape.rim, self.em2, |p| covered(p, r.bounds))
            }
            if a > 0. {
                total.add(Term::Balloon, BALLOON * a / self.em2 + BALLOON)
            }
        }
        for &line in &panel.foreign_tails {
            if through(line, self.shape, self.here.pose.at) {
                total.add(Term::ForeignTail, BALLOON)
            }
        }
        if let Some(tail) = self.here.tail
            && panel.foreign.iter().any(|r| hits(tail.segment, shrink(r.bounds, 0.12)))
        {
            total.add(Term::TailThroughForeign, BALLOON);
        }
    }

    fn pair(
        &self,
        other: Footprint,
        u: &Unit<'_>,
        total: &mut Total<'_>,
        mut candidate: Option<&mut super::cache::Candidate<'_>>,
        index: usize,
    ) {
        let b = self.here.bounds;
        let v = &u.variants[other.pose.variant];
        let em = self.em;
        if overlaps(b, other.bounds, 0.5 * em) {
            let measure = || count_inside(self.shape, self.here.pose.at, v, other.pose.at);
            let inside = match candidate.as_mut() {
                Some(cache) => cache.count(index, measure),
                None => measure(),
            };
            if inside > 0 {
                let ratio = inside as f64 / self.shape.samples.len() as f64;
                total.add(Term::Balloon, BALLOON * ratio * self.area / self.em2 + BALLOON);
            } else {
                total.add(Term::Tangent, 0.6)
            }
        }
        let (early, late) = if u.order < self.item.order { (other.bounds, b) } else { (b, other.bounds) };
        let backward = (late.center().x - early.center().x) * self.scene.forward() < 0.;
        let limit = if backward { early.bottom() } else { early.y } - 0.25 * em;
        if self.item.role != Role::Sound && u.role != Role::Sound && late.y < limit {
            let width = late.right().min(early.right()) - late.x.max(early.x);
            total.add(Term::Order, ORDER_BASE + 1.2 * (limit - late.y) / em + if width > 0. { 1. } else { 0. });
        }
        if let (Some(a), Some(b)) = (self.here.tail, other.tail) {
            let d = gap(a.segment, b.segment);
            if d == 0. {
                total.add(Term::Cross, 15.)
            } else if d < 0.6 * em && length(a.target - b.target) > em {
                total.add(Term::Cross, 0.4 * 15.)
            }
        }
        use super::cache::Contact;
        let classify = || {
            [(self.here.tail, v, other.pose.at), (other.tail, self.shape, self.here.pose.at)].map(
                |(connector, shape, at)| {
                    let Some(tail) = connector else { return Contact::Clear };
                    if through(tail.segment, shape, at) {
                        Contact::Core
                    } else if shape
                        .bodies
                        .iter()
                        .any(|body| hits(tail.segment, shrink(body.bounds.translate(at), 0.12)))
                    {
                        Contact::Inset
                    } else {
                        Contact::Clear
                    }
                },
            )
        };
        let contacts = match candidate {
            Some(cache) => cache.tails(index, classify),
            None => classify(),
        };
        for contact in contacts {
            match contact {
                Contact::Clear => {}
                Contact::Core => total.add(Term::TailConflict, BALLOON),
                Contact::Inset => total.add(Term::TailThrough, 20.),
            }
        }
    }

    fn preferences(&self, total: &mut Total<'_>) {
        let at = self.here.pose.at;
        let em = self.em;
        if let Some(tail) = self.here.tail {
            let from = tail.segment[0];
            for body in self.shape.bodies.iter().skip(1) {
                if hits([from, tail.target], body.bounds.translate(at).expand(0.8 * em)) {
                    total.add(Term::OwnTail, 25.);
                }
            }
            let d = length(from - tail.target);
            if matches!(self.item.target, Target::OffPanel { .. }) {
                total.add(Term::Side, (3. * (d - 1.2 * em).max(0.) + 3. * 3. * (d - 3. * em).max(0.)) / em);
            } else {
                let ideal = (2. * em).max(0.7 * self.shape.bodies[0].bounds.height);
                total.add(Term::Distance, if d < ideal { 0.7 * (ideal - d) / em } else { 0.18 * (d - ideal) / em });
                if d < 0.7 * em {
                    total.add(Term::TooClose, 3.)
                }
                if d > 6. * em {
                    total.add(Term::LongTail, 0.3 * (d - 6. * em) / em)
                }
                if at.y > tail.target.y {
                    total.add(Term::Below, 0.3 * (at.y - tail.target.y) / em)
                }
                self.crossed_figures(tail, d, total);
            }
        }
        if self.item.role == Role::Sound
            && let Some(p) = self.item.near
        {
            total.add(Term::EffectDistance, 0.5 * length(at - p) / em)
        }
    }

    fn height(&self, first: Option<usize>, bias: f64, total: &mut Total<'_>) {
        if self.item.role != Role::Sound && self.item.position.is_none() {
            let b = self.here.bounds;
            let s = self.scene;
            let em = self.em;
            let note = self.item.role == Role::Note;
            let height = if note { (s.bounds.bottom() - b.bottom()).max(0.) } else { b.y - s.bounds.y };
            total.add(Term::Height, bias * (0.1 * height) / em);
            if !note && Some(self.item.order) == first {
                let start = if s.forward() == 1. { b.x - s.bounds.x } else { s.bounds.right() - b.right() };
                total.add(Term::Start, 0.03 * start / em);
            }
        }
    }

    fn crossed_figures(&self, tail: Connector, d: f64, total: &mut Total<'_>) {
        let from = tail.segment[0];
        let tip = from + scale(unit(tail.target - from), d * 0.55);
        for f in &self.scene.faces {
            let head = Rect::new(f.x, f.y - 0.3 * f.height, f.width, 1.3 * f.height);
            if hits([from, tip], shrink(head, 0.1)) {
                total.add(Term::OtherFace, if head.contains(tail.target) { 1. } else { OTHER_FACE });
            }
        }
        let torso = |f: Rect| Rect::new(f.x - 0.2 * f.width, f.bottom(), 1.4 * f.width, 1.6 * f.height);
        let speaker = self.item.target.anchor();
        for (i, a) in self.scene.panel.anchors.iter().enumerate() {
            if Some(i) != speaker && a.face.is_some_and(|f| hits(tail.segment, torso(f))) {
                total.add(Term::TailOverFigure, 5.);
            }
        }
        for &face in &self.scene.panel.faces {
            let figure = torso(face);
            if !face.contains(tail.target) && !figure.contains(tail.target) && hits(tail.segment, figure) {
                total.add(Term::TailOverFigure, 5.);
            }
        }
    }
}
