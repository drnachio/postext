//! The paragraph terminator must not earn a spurious last line.
use crate::{Breaker, ItemKind::*, Items, KP_INFINITY, LoosenessMode, Options, items::flag::WORD_SPACE};

fn paragraph() -> (Items, Options) {
    let mut items = Items::default();
    items.push(Box, 21.564, 0., 0., 0., 0, 4., 0., 0.);
    items.push(Glue, 2.4, 0., 0., 0., WORD_SPACE, 0., 0., 0.);
    items.push(Box, 14.64, 0., 0., 0., 0, 3., 0., 0.);
    items.push(Glue, 0., 9_007_199_254_740_991., 0., 0., 0, 0., 0., 0.);
    items.push(Penalty, 0., 0., 0., -KP_INFINITY, 0, 0., 0., 0.);
    let options = Options {
        widths: vec![23.],
        uniform_from: Some(0),
        normal_space_width: 2.4,
        max_stretch_ratio: 1.,
        runt_penalty: 1000.,
        runt_min_width: 48.,
        ragged_stretch: 36.,
        ..Options::default()
    };
    (items, options)
}

#[test]
fn short_last_lines_cannot_evade_their_cost_or_make_a_longer_setting() {
    let (items, mut o) = paragraph();
    for shortcut in [true, false] {
        let mut solver = Breaker::new();
        solver.set_short_cut(shortcut);
        for mode in [LoosenessMode::TwoPass, LoosenessMode::Single] {
            o.looseness_mode = mode;
            for goal in [0, 1, -1] {
                o.looseness = goal;
                for fixed in [vec![], vec![1], vec![1, 4], vec![1, 3], vec![1, 3, 4]] {
                    o.fixed_breaks = fixed;
                    for graded in [false, true] {
                        o.runt_graded = graded;
                        assert_eq!(solver.breakpoints(&items, &o), [1, 4], "{shortcut} {mode:?} {goal} {graded}");
                    }
                }
            }
        }
        assert_eq!(solver.short_cuts().0 != 0, shortcut);
    }
}

#[test]
fn actual_blank_lines_from_authored_hard_breaks_survive() {
    let (mut items, mut o) = paragraph();
    o.runt_penalty = 0.;
    items.kind[1] = Penalty;
    items.width[1] = 0.;
    items.penalty[1] = -KP_INFINITY;
    items.kind[2] = Penalty;
    items.width[2] = 0.;
    items.penalty[2] = -KP_INFINITY;
    items.kind[3] = Box;
    items.width[3] = 12.;
    items.stretch[3] = 0.;
    assert_eq!(Breaker::new().breakpoints(&items, &o), [1, 2, 4]);
}

#[test]
fn the_exclusion_applies_only_to_the_unprinted_closing_stretch() {
    let (items, _) = paragraph();
    assert!(items.legal_break(1));
    assert!(!items.legal_break(3));
    assert!(items.legal_break(4));

    for change in 0..7 {
        let mut next = items.clone();
        match change {
            0 => next.flags[3] = WORD_SPACE,
            1 => next.width[3] = 2.,
            2 => next.shrink[3] = 1.,
            3 => next.stretch[3] = 0.,
            4 => next.width[4] = 2.,
            5 => next.penalty[4] = 0.,
            _ => next.push(Box, 3., 0., 0., 0., 0, 1., 0., 0.),
        }
        assert!(next.legal_break(3), "{change}");
    }
    let mut finite = items;
    finite.stretch[3] = 100.;
    assert!(!finite.legal_break(3));
}

#[test]
fn varying_measures_and_late_fixed_breaks_still_end_on_the_penalty() {
    let (mut items, mut options) = paragraph();
    let mut solver = Breaker::new();
    options.widths = vec![24., 30., 27.];
    options.uniform_from = Some(2);
    for count in [1, 2, 7, 139, 1024] {
        items.clear();
        for word in 0..count {
            if word > 0 {
                items.push(Glue, 2.4, 1., 0.6, 0., WORD_SPACE, 0., 0., 0.);
            }
            items.push(Box, 17. + f64::from(word % 4), 0., 0., 0., 0, 3., 0., 0.);
        }
        let mut expected = (1..2 * count - 1).step_by(2).collect::<Vec<_>>();
        let filler = 2 * count - 1;
        expected.push(filler + 1);
        items.push(Glue, 0., 50., 0., 0., 0, 0., 0., 0.);
        items.push(Penalty, 0., 0., 0., -KP_INFINITY, 0, 0., 0., 0.);
        for stretch in [50., 9_007_199_254_740_991.] {
            items.stretch[filler as usize] = stretch;
            for goal in [0, -1, 1] {
                options.looseness = goal;
                options.fixed_breaks.clear();
                assert_eq!(solver.breakpoints(&items, &options), expected);
                options.fixed_breaks.clone_from(&expected);
                *options.fixed_breaks.last_mut().unwrap() = filler;
                assert_eq!(solver.breakpoints(&items, &options), expected);
            }
        }
    }
}
