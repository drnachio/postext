//! Differential tests of exact and bounded negative-looseness searches.
use super::{Breaker, ItemKind, Items, KP_INFINITY, Options, Random, WORD_SPACE, options, paragraph};
use crate::{
    LoosenessMode,
    dp::{Pass, Search},
};

fn repeat(n: usize, reward: bool) -> Items {
    let mut items = Items::default();
    for i in 0..n {
        if i > 0 {
            if reward {
                items.push(ItemKind::Penalty, 0., 0., 0., -999., 0, 0., 0., 0.);
            } else {
                items.push(ItemKind::Glue, 4., 4., 1., 0., WORD_SPACE, 0., 0., 0.);
            }
        }
        items.push(ItemKind::Box, 20., 0., 0., 0., 0, 5., 0., 0.);
    }
    items.push(ItemKind::Glue, 0., 9_007_199_254_740_991., 0., 0., 0, 0., 0., 0.);
    items.push(ItemKind::Penalty, 0., 0., 0., -KP_INFINITY, 0, 0., 0., 0.);
    items
}

fn shorter() -> Options {
    Options {
        widths: vec![171.],
        uniform_from: Some(0),
        normal_space_width: 4.,
        max_stretch_ratio: 2.,
        runt_penalty: 1000.,
        runt_min_width: 34.,
        looseness: -1,
        ..Options::default()
    }
}

#[test]
fn the_complete_search_remains_available_when_longer_chains_win() {
    let items = repeat(64, true);
    let mut o = Options { ragged_stretch: 1e6, ..shorter() };
    let mut search = Search::default();
    let pass = Pass { looseness: -1, constrained: false, exact_limits: false, skip_loose: true };
    assert!(!search.run(&items, &o, pass));
    assert!(search.gave_up_short_cut);
    let mut worker = Breaker::new();
    let actual = worker.breakpoints(&items, &o).to_vec();
    o.looseness_mode = LoosenessMode::Single;
    assert_eq!(worker.breakpoints(&items, &o), actual);
    assert!(actual.len() > 50);
}

#[test]
fn repeated_words_keep_only_a_bounded_number_of_live_states() {
    let mut o = shorter();
    let mut previous = 0;
    for words in [32, 64, 128, 256, 512] {
        let items = repeat(words, false);
        let mut bounded = Breaker::new();
        let mut full = Breaker::new();
        o.looseness_mode = LoosenessMode::TwoPass;
        let a = bounded.breakpoints(&items, &o).to_vec();
        o.looseness_mode = LoosenessMode::Single;
        let b = full.breakpoints(&items, &o);
        assert_eq!(a, b);
        let (live, before) = (bounded.search.peak_active, full.search.peak_active);
        let (used, total) = (bounded.search.arena.len(), full.search.arena.len());
        eprintln!("{words} words, peak active {before} -> {live}, arena {total} -> {used}");
        assert!(live < 128 && live < before);
        assert!(used < total && (previous == 0 || used < previous * 3));
        previous = used;
    }
}

#[test]
fn the_exact_search_wins_or_proves_the_same_shorter_choice() {
    let mut checked = Breaker::new();
    let mut full = Breaker::new();
    full.set_short_cut(false);
    let mut rng = Random(0x592711);
    let mut shorter = 0;
    let cases = if cfg!(debug_assertions) { 1024 } else { 16384 };
    for n in 0..cases {
        let grid = n % 2 == 0;
        let space = if grid { 10. } else { 8.66 };
        let count = 6 + rng.below(42) as usize;
        let mut items = paragraph(&mut rng, count, grid, space, space * 0.8, space * 0.35);
        let mut o = options(&mut rng, grid, space);
        let mut remaining = rng.below(8);
        while remaining > 0 {
            o.widths.insert(0, 35. + rng.unit() * 500.);
            remaining -= 1;
        }
        o.uniform_from = Some((o.widths.len() - 1) as u32);
        if n % 4 == 0 {
            o.avoid_hyphen_at_lines = vec![2, 6, 9];
        }
        if n % 3 == 0 {
            o.ragged_stretch = space * 4.;
        }
        if n % 7 == 0 {
            o.tracking_per_char = 0.65;
        }
        if n % 5 == 0 {
            o.rules.ladder_run = 1;
            o.rules.ladder_demerits = 5000.;
        }
        if n % 6 == 0 {
            o.rules.last_word_demerits = 3000.;
        }
        if n % 11 == 0 {
            o.hyphenation_zone = Some(0.25);
        }
        if n % 8 == 0 {
            o.fitness_class_demerit = 0.;
            o.consecutive_hyphen_demerit = 0.;
        }
        if n % 13 == 0 {
            o.widths.fill(75.);
        }
        for i in 0..items.len() - 2 {
            match items.kind[i] {
                ItemKind::Glue if rng.below(9) == 0 => items.penalty[i] = 500.,
                ItemKind::Penalty => {
                    if n % 5 == 0 {
                        items.post_width[i] = if grid { 5. } else { 2.57 };
                        items.post_chars[i] = 1.;
                    }
                    if n % 11 == 0 {
                        items.flags[i] |= 2;
                    }
                    if n % 19 == 0 {
                        items.penalty[i] = -50.;
                    }
                    if n % 23 == 0 && rng.below(12) == 0 {
                        items.penalty[i] = -KP_INFINITY;
                    }
                }
                _ => {}
            }
        }
        let natural = full.breakpoints(&items, &o).to_vec();
        if n % 9 == 0 {
            o.fixed_breaks.extend(natural.iter().take(2));
        }
        o.looseness = -1 - (rng.below(3) as i32);
        let expected = full.breakpoints(&items, &o);
        shorter += usize::from(expected.len() < natural.len());
        assert_eq!(checked.breakpoints(&items, &o), expected, "paragraph {n}, options {o:?}");
    }
    assert!(shorter > 0);
}

#[test]
fn the_longer_bucket_must_lose_strictly() {
    use crate::{node::Node, shorter::Shorter};
    let node = |line, fitness, total_demerits| Node { line, fitness, total_demerits, ..Node::default() };
    let items = repeat(64, false);
    let mut o = shorter();
    o.widths = vec![22., 55., 62., 90., 101.];
    o.fixed_breaks = vec![1, 3, 5, 7, 9, 11];
    let mut s = Shorter::new(&items, &o, 8, 1).unwrap();
    // Counts before the uniform suffix are incomparable. Keep every
    // order even where a later line of the same fitness costs less.
    let mut nodes = vec![
        node(1, 1, 1.),
        node(2, 1, 1.),
        node(6, 1, 7.),
        node(8, 1, 9.),
        node(9, 1, 7.),
        node(10, 1, 4.),
        node(19, 1, 3.),
        node(20, 2, 1.),
        node(21, 1, 2.),
    ];
    assert!(s.compact(&mut nodes, false));
    assert_eq!(nodes.iter().map(|n| n.line).collect::<Vec<_>>(), [1, 2, 6, 8, 9, 10, 20, 21]);
    let mut ending = vec![node(22, 2, 1.), node(9, 1, 1.)];
    assert!(!s.compact(&mut ending, true));
    ending.reverse();
    assert!(!s.compact(&mut ending, true));
    ending[1].total_demerits = 2.;
    assert!(s.compact(&mut ending, true));
    ending[1].total_demerits = f64::NAN;
    assert!(!s.compact(&mut ending, true));
    assert!(Shorter::new(&items, &o, 8, 2).is_none());
    o.rules.stack_demerits = Some(400.);
    assert!(Shorter::new(&items, &o, 8, 1).is_none());
    o.rules.stack_demerits = None;
    let mut unfinished = items;
    *unfinished.penalty.last_mut().unwrap() = -50.;
    assert!(Shorter::new(&unfinished, &o, 8, 1).is_none());
}
