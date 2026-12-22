//! Exact overlap counts for repeated neighbours in one search. The
//! concession level changes the panel rules, never the translated core.
//! A pool span is unique to one unit and variant and never moves.

use super::{Connector, Contest, Level, Pose, Target, cost::Footprint, score::Prefix};
use std::ops::Range;

// The common case has 49 samples per body. Larger groups fall back
// to the same direct calculation. Do not allocate a pair matrix.
const EMPTY: u8 = u8::MAX;
const MAX_ROWS: usize = 256;
const MAX_COUNTS: usize = 65536;
const WIDTH: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Contact {
    Clear,
    Core,
    Inset,
}

#[derive(Clone, Copy)]
struct Intersection {
    inside: u8,
    tails: Option<[Contact; 2]>,
}
impl Intersection {
    const EMPTY: Self = Self { inside: EMPTY, tails: None };
}

struct Row {
    span: usize,
    other: Pose,
    offset: usize,
}

// Allocate compact blocks for the candidates reached by repeated scans.
// The bound is 16 blocks of 128 slots for each table.
type Slots<T> = [Option<Box<[Option<T>]>>; 16];

fn slot<T: Copy>(table: &mut Slots<T>, index: usize) -> Option<&mut Option<T>> {
    let chunk = table.get_mut(index / 128)?;
    let rows = chunk.get_or_insert_with(|| vec![None; 128].into_boxed_slice());
    Some(&mut rows[index % 128])
}

#[derive(Default)]
pub(super) struct Cache {
    scenes: [Slots<Prefix>; 3],
    tails: Slots<Connector>,
    rows: Vec<Row>,
    counts: Vec<Intersection>,
}

pub(super) struct Scan {
    start: usize,
    offsets: [usize; WIDTH],
}

impl Cache {
    /// One ray exit per translated body, independent of the concessions
    /// and of all the neighbours chosen so far.
    pub fn placed(&mut self, c: &Contest<'_>, pose: Pose, index: usize) -> Footprint {
        let item = &c.units[pose.unit];
        if matches!(item.target, Target::None) {
            return c.placed(pose);
        }
        let Some(stored) = slot(&mut self.tails, index) else { return c.placed(pose) };
        if stored.is_none() {
            *stored = Connector::for_pose(c.scene, item, pose)
        }
        Footprint { pose, bounds: item.variants[pose.variant].bounds.translate(pose.at), tail: *stored }
    }

    pub fn scan(&mut self, span: Range<usize>, others: impl Iterator<Item = Pose>) -> Scan {
        let mut offsets = [usize::MAX; WIDTH];
        for (slot, other) in offsets.iter_mut().zip(others) {
            if let Some(row) = self.rows.iter().rev().find(|r| {
                let p = r.other;
                r.span == span.start
                    && p.unit == other.unit
                    && p.variant == other.variant
                    && p.at.x.to_bits() == other.at.x.to_bits()
                    && p.at.y.to_bits() == other.at.y.to_bits()
            }) {
                *slot = row.offset;
            } else if self.rows.len() < MAX_ROWS && span.len() <= MAX_COUNTS - self.counts.len() {
                let offset = self.counts.len();
                *slot = offset;
                self.rows.push(Row { span: span.start, other, offset });
                self.counts.resize(offset + span.len(), Intersection::EMPTY);
            }
        }
        Scan { start: span.start, offsets }
    }

    pub fn candidate<'a>(&'a mut self, scan: &'a Scan, index: usize, level: Level, scene: bool) -> Candidate<'a> {
        Candidate {
            prefix: if scene { slot(&mut self.scenes[level as usize], index) } else { None },
            scan,
            counts: &mut self.counts,
            relative: index - scan.start,
        }
    }
}

pub(super) struct Candidate<'a> {
    pub prefix: Option<&'a mut Option<Prefix>>,
    scan: &'a Scan,
    counts: &'a mut [Intersection],
    relative: usize,
}

impl Candidate<'_> {
    fn entry(&mut self, neighbour: usize) -> Option<&mut Intersection> {
        let &offset = self.scan.offsets.get(neighbour)?;
        if offset == usize::MAX {
            return None;
        }
        Some(&mut self.counts[offset + self.relative])
    }

    pub fn tails(&mut self, neighbour: usize, measure: impl FnOnce() -> [Contact; 2]) -> [Contact; 2] {
        let Some(entry) = self.entry(neighbour) else { return measure() };
        *entry.tails.get_or_insert_with(measure)
    }

    #[inline]
    pub fn count(&mut self, neighbour: usize, measure: impl FnOnce() -> usize) -> usize {
        let Some(entry) = self.entry(neighbour) else { return measure() };
        if entry.inside != EMPTY {
            return usize::from(entry.inside);
        }
        let inside = measure();
        entry.inside = u8::try_from(inside).unwrap_or(EMPTY);
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;

    fn neighbour(x: f64) -> Pose {
        Pose { unit: 2, variant: 1, at: Point::new(x, 7.), level: Level::Strict }
    }

    #[test]
    fn overlaps_follow_geometry_and_not_neighbour_order() {
        let mut saved = Cache::default();
        let a = neighbour(0.);
        let b = neighbour(4.);
        let first = saved.scan(7..11, [a, b].into_iter());
        let mut row = saved.candidate(&first, 7, Level::Strict, true);
        *row.prefix.take().unwrap() = Some(super::super::Score::default().into());
        let contacts = [Contact::Inset, Contact::Core];
        assert_eq!(row.tails(0, || contacts), contacts);
        assert_eq!(row.count(0, || 2), 2);
        assert_eq!(row.count(1, || 3), 3);
        assert_eq!(saved.candidate(&first, 8, Level::Strict, true).count(0, || 4), 4);
        let reordered = saved.scan(7..11, [b, Pose { level: Level::Cover, ..a }].into_iter());
        let mut again = saved.candidate(&reordered, 7, Level::Cover, true);
        assert_eq!(again.tails(1, || panic!()), contacts);
        assert_eq!(again.tails(0, || [Contact::Clear; 2]), [Contact::Clear; 2]);
        assert_eq!(again.count(1, || panic!()), 2);
        assert_eq!(again.count(0, || panic!()), 3);
        assert!(again.prefix.unwrap().is_none());
        assert!(saved.candidate(&reordered, 7, Level::Strict, true).prefix.unwrap().is_some());
        for pose in [neighbour(-0.), neighbour(f64::from_bits(1)), Pose { variant: 2, ..a }, Pose { unit: 1, ..a }] {
            let fresh = saved.scan(7..11, std::iter::once(pose));
            assert_eq!(saved.candidate(&fresh, 7, Level::Strict, false).count(0, || 0), 0)
        }
        let other = saved.scan(11..15, std::iter::once(a));
        assert_eq!(saved.candidate(&other, 11, Level::Strict, true).count(0, || 7), 7);
    }

    #[test]
    fn larger_work_is_always_computed_and_never_truncated() {
        let mut saved = Cache::default();
        let initial = saved.scan(0..MAX_COUNTS, std::iter::once(neighbour(0.)));
        let mut candidate = saved.candidate(&initial, MAX_COUNTS - 1, Level::Cover, true);
        assert!(candidate.prefix.is_none());
        for v in [255, 299, usize::MAX, 254] {
            assert_eq!(candidate.count(0, || v), v)
        }
        assert_eq!(candidate.count(0, || panic!()), 254);
        assert_eq!(candidate.count(WIDTH, || 978), 978);
        let more = saved.scan(MAX_COUNTS..MAX_COUNTS + 3, std::iter::once(neighbour(0.)));
        let mut fallback = saved.candidate(&more, MAX_COUNTS, Level::Strict, true);
        for result in [[Contact::Core; 2], [Contact::Clear; 2]] {
            assert_eq!(fallback.tails(0, || result), result);
        }
        assert_eq!(fallback.count(0, || 7), 7);
        assert_eq!(fallback.count(0, || 9), 9);
        assert_eq!(saved.counts.len(), MAX_COUNTS);
        assert_eq!(saved.rows.len(), 1);
    }
}
