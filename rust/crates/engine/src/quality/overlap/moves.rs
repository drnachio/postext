//! The changes that clear an overlap. A move is offered only where it lands
//! clear of the other frames.
use super::{AREA, DEPTH, EXCESS, FrameEdge, OverlapChange, Piece, Sheet, allows, ink, ink::Ink, tenth};
use crate::{
    Point, Rect,
    composed::{Pin, anchor, pins},
    vdt::Object,
};
use std::collections::BTreeSet;

/// Times that a move goes on past the frame where it would land.
const STEPS: usize = 8;

impl Piece<'_> {
    /// Moving the centre of an automatic frame can restore some or all
    /// of its picture size. Only the picture bodies can grow. Captions
    /// and the spaces between pictures already have their full depth.
    fn picture_growth(&self) -> f64 {
        let frame = self.frame;
        let Some(scale) = frame.picture_scale.filter(|&s| s > 0. && s < 1.) else { return 0. };
        if self.design["height"] != "auto"
            || !self.design["maxHeight"].is_null()
            || frame.writing.vertical()
            || frame.columns.len() > 1
        {
            return 0.;
        }
        let depth: f64 = self.page.fragments[frame.fragments.clone()]
            .iter()
            .filter_map(|f| match f.object.as_deref() {
                Some(Object::Image(image)) => Some(f.transform.bounds(image.bounds).height),
                _ => None,
            })
            .sum();
        // The overlap is measured on clipped ink. A picture may be at
        // its minimum size with some of the story still beyond the clip.
        if depth > 0. { frame.overflow + depth * (1. / scale - 1.) } else { 0. }
    }
}

/// How far some ink runs past a box.
pub(super) struct Limits {
    /// Top, right, bottom and left. Zero where it stays inside.
    pub sides: [f64; 4],
    /// The ink is no wider and no taller than the box.
    fits: [bool; 2],
}
impl Limits {
    pub fn new(ink: impl Iterator<Item = Rect>, limit: Rect) -> Self {
        let Some(r) = ink.reduce(Rect::union) else { return Self { sides: [0.; 4], fits: [true; 2] } };
        let sides = [limit.y - r.y, r.right() - limit.right(), r.bottom() - limit.bottom(), limit.x - r.x];
        Self { sides: sides.map(|v| v.max(0.)), fits: [r.width <= limit.width + 0.5, r.height <= limit.height + 0.5] }
    }
    pub fn max(&self) -> f64 {
        self.sides.into_iter().fold(0., f64::max)
    }
    /// The way back, when only one side of each axis runs past.
    fn back(&self, least: f64) -> Point {
        let [top, right, bottom, left] = self.sides;
        let way = |fits: bool, before: f64, after: f64| match (before >= least, after >= least) {
            (true, false) if fits => before,
            (false, true) if fits => -after,
            _ => 0.,
        };
        Point::new(way(self.fits[0], left, right), way(self.fits[1], top, bottom))
    }
}

/// The page with some frames in another place.
struct Trial {
    /// The pair to be cleared no longer meets.
    clear: bool,
    /// A frame that moves runs further past what holds it.
    outside: bool,
    /// Ink that would meet in a pair that has no warning: where the moving
    /// piece lies now, and the other piece.
    blockers: Vec<(Rect, Rect)>,
}

fn union(ink: &[&Ink]) -> Option<Rect> {
    ink.iter().map(|i| i.bounds).reduce(Rect::union)
}

impl Sheet<'_> {
    /// The frame and the ones that hang from it.
    pub(super) fn movers(&self, i: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::from([i]);
        loop {
            let hangs = |k: &usize| {
                anchor(self.pieces[*k].design).and_then(|n| self.position(n)).is_some_and(|j| out.contains(&j))
            };
            let next: Vec<_> = (0..self.pieces.len()).filter(|k| !out.contains(k)).filter(hangs).collect();
            if next.is_empty() {
                return out;
            }
            out.extend(next);
        }
    }

    /// How far a frame runs past the page or the box that holds it.
    fn past(&self, i: usize, ink: &[Ink], moved: &BTreeSet<usize>, by: Point) -> f64 {
        let [trim, bleed] = self.laid.sheet;
        let boxes = |text: bool| ink.iter().filter(move |i| i.kind.text() == text).map(|i| i.bounds);
        let page = Limits::new(boxes(true), trim).max().max(Limits::new(boxes(false), bleed).max());
        let Some(host) = self.host(i) else { return page };
        // A host that moves too takes its frames with it.
        let along = matches!(&host.edge, FrameEdge::Frame(n) if self.position(n).is_some_and(|j| moved.contains(&j)));
        let rect = if along { host.rect.translate(by) } else { host.rect };
        page.max(Limits::new(ink.iter().map(|i| i.bounds), rect).max())
    }

    fn attempt(
        &self,
        moved: &BTreeSet<usize>,
        by: Point,
        known: &BTreeSet<(usize, usize)>,
        target: Option<(usize, usize)>,
    ) -> Trial {
        let shifted: Vec<Option<Vec<Ink>>> = self
            .pieces
            .iter()
            .enumerate()
            .map(|(i, p)| moved.contains(&i).then(|| p.ink.iter().map(|k| k.moved(by)).collect()))
            .collect();
        let at = |i: usize| shifted[i].as_deref().unwrap_or(&self.pieces[i].ink);
        for &i in moved.iter().filter(|&&i| !allows(self.pieces[i].design)) {
            let after = self.past(i, at(i), moved, by);
            if after >= EXCESS * self.mm && after > self.past(i, &self.pieces[i].ink, moved, Point::ZERO) + 0.5 {
                return Trial { clear: false, outside: true, blockers: vec![] };
            }
        }
        let mut trial = Trial { clear: true, outside: false, blockers: vec![] };
        for under in 0..self.pieces.len() {
            for over in 0..self.pieces.len() {
                // Two frames that move together stay as they were.
                if moved.contains(&under) == moved.contains(&over) {
                    continue;
                }
                // Lines go round a frame that pushes them wherever it lies.
                let push = self.pieces[over].design["exclude"] == "push";
                let Some((below, above)) = self.meeting((under, at(under)), (over, at(over)), push) else { continue };
                let mut area = 0.;
                let mut pieces = vec![];
                for i in below {
                    let cuts = ink::cuts(i, above.iter().copied(), DEPTH * self.mm);
                    area += ink::area(&cuts.iter().map(|c| c.0).collect::<Vec<_>>());
                    pieces.extend(cuts.iter().map(|(_, c)| {
                        let (own, other) = if moved.contains(&under) { (i, *c) } else { (*c, i) };
                        (own.bounds.translate(Point::new(-by.x, -by.y)), other.bounds)
                    }));
                }
                if area < AREA * self.mm * self.mm {
                    continue;
                }
                if target == Some((under, over)) {
                    trial.clear = false;
                } else if !known.contains(&(under, over)) {
                    trial.blockers.extend(pieces);
                }
            }
        }
        trial
    }

    /// The shortest move along one axis that takes the covers off the ink
    /// under them, in millimetres. Where it would land on another frame it
    /// goes on past it.
    pub(super) fn clearing(
        &self,
        hidden: &[&Ink],
        covers: &[&Ink],
        moved: &BTreeSet<usize>,
        known: &BTreeSet<(usize, usize)>,
        target: (usize, usize),
    ) -> Option<(f64, f64)> {
        let (hidden, covers) = (union(hidden)?, union(covers)?);
        type Past = fn(Rect, Rect) -> f64;
        // The unit vector of each way, and how far a piece goes to be past
        // another.
        let ways: [(f64, f64, Past); 4] = [
            (1., 0., |m, b| b.right() - m.x),
            (-1., 0., |m, b| m.right() - b.x),
            (0., 1., |m, b| b.bottom() - m.y),
            (0., -1., |m, b| m.bottom() - b.y),
        ];
        // Never short of the distance.
        let up = |v: f64| (v / self.mm * 10. - 1e-6).ceil() / 10.;
        let mut best: Option<(f64, Point)> = None;
        for (x, y, past) in ways {
            let mut length = up(past(covers, hidden).max(0.));
            for _ in 0..STEPS {
                if length <= 0. || best.is_some_and(|(b, _)| length >= b) {
                    break;
                }
                let by = Point::new(x * length * self.mm, y * length * self.mm);
                let trial = self.attempt(moved, by, known, Some(target));
                if !trial.clear || trial.outside {
                    break;
                }
                if trial.blockers.is_empty() {
                    best = Some((length, Point::new(x * length, y * length)));
                    break;
                }
                let next = up(trial.blockers.iter().map(|&(m, b)| past(m, b)).fold(f64::NEG_INFINITY, f64::max));
                if next <= length {
                    break;
                }
                length = next;
            }
        }
        best.map(|(_, p)| (p.x + 0., p.y + 0.))
    }

    /// Ways to bring a frame inside its limit.
    pub(super) fn inward(
        &self,
        i: usize,
        edge: &FrameEdge,
        past: &Limits,
        known: &BTreeSet<(usize, usize)>,
    ) -> Vec<OverlapChange> {
        let mut out = vec![];
        let least = EXCESS * self.mm;
        let piece = &self.pieces[i];
        let (frame, design) = (piece.frame, piece.design);
        let own = design["fieldPaths"].as_object();
        let path = |key: &str| {
            let set = own.and_then(|o| o.get(key)).and_then(|v| v.as_str());
            set.map_or_else(|| format!("{}/{key}", frame.config_path), str::to_owned)
        };
        // A frame that hangs from its foot stays out however short it is.
        let pin = if design["grid"].is_object() || !design["placement"].is_object() {
            Pin::Start
        } else {
            let side = design["placement"]["anchor"]["edge"].as_str().unwrap_or_default();
            pins(side, Rect::default(), anchor(design).is_some()).2
        };
        let middle = matches!(pin, Pin::Middle);
        let excess = if middle { past.sides[0].max(past.sides[2]) } else { past.sides[2] };
        let depth = |i: usize| self.rect(i).height;
        if excess >= least && frame.rotate == 0. && !matches!(pin, Pin::End) {
            // With a centred anchor, resizing either frame moves each edge
            // by half the change. Allow for the side that sticks out farther.
            let change = if middle { 2. * excess } else { excess };
            // Match the overflow proposals. Subtracting two page coordinates
            // can leave an integral number of millimetres just below or above it.
            let room = ((depth(i) - change) / self.mm + 1e-6).floor();
            if room > 0. {
                out.push(OverlapChange::MaxHeight { path: path("maxHeight"), value: room });
                let story = !frame.fragments.is_empty();
                if story && design["overflow"]["continueIn"].is_null() && design["next"].is_null() {
                    out.push(OverlapChange::ContinueNextPage { path: path("overflow/continueIn") });
                }
            }
            if let FrameEdge::Frame(name) = edge
                && let Some(host) = self.position(name)
                && self.pieces[host].frame.rotate == 0.
            {
                let growth = if middle { piece.picture_growth() } else { 0. };
                let value = ((depth(host) + change + growth) / self.mm - 1e-6).ceil();
                let frame = self.pieces[host].frame;
                let path = format!("{}/minHeight", frame.config_path);
                out.push(OverlapChange::MinHeight { path, value, frame: frame.name.clone() });
            }
        }
        let back = past.back(least);
        let (dx, dy) = (tenth(back.x / self.mm), tenth(back.y / self.mm));
        if back != Point::ZERO {
            let trial = self.attempt(&self.movers(i), Point::new(dx * self.mm, dy * self.mm), known, None);
            if !trial.outside && trial.blockers.is_empty() {
                out.push(OverlapChange::Move { frame: frame.name.clone(), dx, dy });
            }
        }
        out
    }
}
