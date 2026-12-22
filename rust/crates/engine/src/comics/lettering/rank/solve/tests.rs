//! Independent, exhaustive check of every legal small partition. No
//! dynamic programming, pruning, predecessor storage or width cache.
use super::super::BreakPoint;
use super::*;
use std::ops::Range;

fn width(range: Range<usize>, seed: usize) -> f64 {
    if seed == 0 {
        return 8.;
    } // many exact ties
    ((range.len() * seed + range.start * 5 + range.end * 13) % 31) as f64 + 1.
}

fn enumerate(points: &[BreakPoint], trial: Trial<'_>, seed: usize) -> Option<Vec<usize>> {
    let n = trial.bands.len();
    let end = points.len() - 1;
    let mut best = None;
    let mut low = f64::INFINITY;
    // Integer order visits earlier predecessors first, starting at
    // the penultimate cut and proceeding backwards to break ties.
    'mask: for mask in 0..1usize << end {
        if mask.count_ones() as usize + 1 != n {
            continue;
        }
        let mut cuts = Vec::new();
        let mut start = 0;
        let mut total = 0.;
        for (i, p) in points.iter().enumerate() {
            let length = width(start..p.end, seed);
            if i < end && mask & (1 << i) == 0 {
                if p.forced || (length > trial.width * 2.6 && length > trial.limit) {
                    continue 'mask;
                }
                continue;
            }
            let target = trial.bands[cuts.len()] * trial.width;
            let fit = (length - target) / trial.width;
            let mut cost = (12. / n as f64) * (fit * fit) + p.penalty * trial.weight;
            if length > trial.width * 1.15 {
                cost += 5. * (length / trial.width - 1.15) + 1.
            }
            if length > trial.limit {
                cost += 20. * ((length - trial.limit) / trial.limit) + 20.
            }
            if i == end && n >= 2 && length / target < 0.5 {
                cost += 6. * (0.5 - length / target)
            }
            total += cost;
            cuts.push(i);
            start = p.next;
        }
        if total < low {
            best = Some(cuts);
            low = total;
        }
    }
    best
}

#[test]
fn each_trial_matches_all_partitions_including_nonmonotone_advances() {
    let mut work = Scratch::default();
    for size in 1..=8 {
        for seed in 0..=23 {
            let points = (1..=size)
                .map(|p| BreakPoint {
                    end: p,
                    next: p,
                    forced: p == size || (p * seed + 9) % 11 == 1,
                    penalty: if seed == 0 { 0. } else { (p % 5) as f64 - 2. },
                    in_word: false,
                })
                .collect::<Vec<_>>();
            let mut table = Table::new(&"a".repeat(size), &points, |range| Ok(width(range, seed))).unwrap();
            for n in 1..=size {
                for limit in [f64::INFINITY, 7., 12., 31.] {
                    let trial = Trial { bands: bands(n), width: limit.min(27.), limit, weight: 0.5, cancel: None };
                    let actual = work.best(&mut table, trial).unwrap().then(|| work.cuts.clone());
                    let expected = enumerate(&points, trial, seed);
                    assert_eq!(actual, expected, "size {size}, seed {seed}, height {n}, limit {limit}");
                }
            }
        }
    }
}

#[test]
fn work_budget_stops_before_another_measure() {
    let p = [BreakPoint { end: 1, next: 1, forced: true, penalty: 0., in_word: false }];
    let mut table = Table::new("x", &p, |_| panic!("measured beyond budget")).unwrap();
    let mut scratch = Scratch { visits: MAX_VISITS, ..Scratch::default() };
    let trial = Trial { bands: bands(1), width: 10., limit: 20., weight: 1., cancel: None };
    assert!(matches!(scratch.best(&mut table, trial), Err(Error::Limit(_))));
}
