//! Native dialogue ranking at the public API boundary.
use postext_engine::{CancellationToken, Error, comics::lettering::*};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    ops::Range,
    sync::Arc,
};

const SETTINGS: LineSettings =
    LineSettings { em: 10., pitch: 12., vertical: false, japanese: false, max_column_chars: 8 };
fn cut(end: usize, forced: bool) -> BreakPoint {
    BreakPoint { end, next: end, forced, in_word: false, penalty: 0. }
}
fn points(n: usize) -> Vec<BreakPoint> {
    (1..=n).map(|p| cut(p, p == n)).collect()
}
fn width(r: Range<usize>) -> postext_engine::Result<f64> {
    Ok(r.len() as f64 * 10.)
}

#[test]
fn ranking_is_stable_across_constraints_and_retained_results() {
    let p = points(10);
    let measured = RefCell::new(BTreeSet::new());
    let mut search = LineSearch::new("abcdefghij", &p, SETTINGS, |r| {
        assert!(measured.borrow_mut().insert((r.start, r.end)));
        // A non-additive face. The first pair joins.
        if r == (0..2) { Ok(12.) } else { width(r) }
    })
    .unwrap();
    assert!(measured.borrow().is_empty());
    let first = search.rank(1.8, None).unwrap().to_vec();
    let count = measured.borrow().len();
    assert!(first.windows(2).all(|a| a[0].score <= a[1].score));
    assert!(first.iter().flat_map(|fit| fit.lines.iter()).any(|l| l.units == (0..2) && l.width == 12.));
    let aspect = search.rank(0.9, None).unwrap();
    assert_eq!(measured.borrow().len(), count);
    assert_ne!(aspect, first);
    for a in aspect {
        assert!(first.iter().any(|b| Arc::ptr_eq(&a.lines, &b.lines)))
    }
    for l in [8., 52., 39., 26., 80.] {
        search.rank(1.5, Some(l)).unwrap();
    }
    // After eviction the result must be reconstructed identically.
    assert_eq!(search.rank(1.8, None).unwrap(), first);
    for target in [f64::NAN, -1., 0., f64::from_bits(1)] {
        assert!(search.rank(target, None).is_err());
    }
    assert!(search.rank(1., Some(f64::INFINITY)).is_err());
    assert_eq!(search.into_ranked(), first);
}

#[test]
fn isolated_punctuation_single_kanji_and_in_word_costs() {
    let mut p = points(2);
    p[0].in_word = true;
    p[0].penalty = 3.;
    for japanese in [false, true] {
        let style = LineSettings { japanese, ..SETTINGS };
        let mut search = LineSearch::new("。日", &p, style, width).unwrap();
        let groups = search.rank(1., None).unwrap();
        let pair = groups.iter().find(|c| c.lines.len() == 2).unwrap();
        assert_eq!(pair.lines[0].lone_penalty, 9.);
        assert_eq!(pair.lines[1].lone_penalty, 4.);
        assert_eq!(pair.word_cuts, 1);
        assert_eq!(pair.break_cost, if japanese { 16. } else { 14.5 });
        assert_eq!(pair.aspect, 10. / 22.);
        p[0].forced = true;
        p[0].penalty = 0.;
        let mut forced = LineSearch::new("。日", &p, style, width).unwrap();
        assert_eq!(forced.rank(1., None).unwrap()[0].break_cost, 0.);
        p[0].forced = false;
        p[0].penalty = 3.;
    }
}

#[test]
fn empty_lines_hard_breaks_and_utf16_spacing() {
    let text = LetterText::plain("𝄞\n\n字\n");
    let p = text.break_points(BreakPolicy::default());
    let mut search = LineSearch::new(text.text(), &p, SETTINGS, width).unwrap();
    let [single] = search.rank(1.8, None).unwrap() else { panic!() };
    assert_eq!(single.lines.iter().map(|l| l.units.clone()).collect::<Vec<_>>(), [0..2, 3..3, 4..5, 6..6]);
    assert_eq!(single.break_cost, 0.);
    let p = [cut(0, true)];
    let mut empty = LineSearch::new("", &p, SETTINGS, width).unwrap();
    assert!(empty.rank(1.8, None).unwrap().is_empty());
}

#[test]
fn keep_explicit_lines_above_the_normal_search_height() {
    let p = (1..=2050).map(|i| cut(i, true)).collect::<Vec<_>>();
    let mut search = LineSearch::new(&"a".repeat(p.len()), &p, SETTINGS, width).unwrap();
    let [forced] = search.rank(1.8, None).unwrap() else { panic!() };
    assert_eq!(forced.lines.len(), p.len());
    assert_eq!(forced.lines.last().unwrap().units, 2049..2050);
}

#[test]
fn width_limit_early_stop_even_when_the_final_pair_joins() {
    let p = points(2);
    let mut search = LineSearch::new("ab", &p, SETTINGS, |r| if r == (0..1) { Ok(60.) } else { width(r) }).unwrap();
    let narrow = search.rank(1.8, Some(12.)).unwrap();
    assert!(!narrow.is_empty() && narrow.iter().all(|c| c.lines.len() == 2));
    assert!(search.rank(1.8, None).unwrap().iter().any(|c| c.lines.len() == 1));
}

#[test]
fn vertical_style_clamps_both_extremes() {
    let style = &Presets::new(13., "ja").styles().unwrap()[0];
    let mut s = LineSettings::from_style(style, " Ja_jp ", true);
    assert!(s.japanese);
    assert_eq!(s.default_aspect(), 1.3);
    assert_eq!(SETTINGS.default_aspect(), 1.8);
    s.max_column_chars = 3;
    let p = points(9);
    let mut search = LineSearch::new("一二三四五六七八九", &p, s, width).unwrap();
    let standard = search.rank(1.3, None).unwrap().to_vec();
    assert_eq!(standard, search.rank(1.3, Some(999.)).unwrap());
    assert_eq!(standard, search.rank(1.3, Some(3. * s.em + 0.01)).unwrap());
    let narrow = search.rank(1.3, Some(1.)).unwrap().to_vec();
    assert_eq!(narrow, search.rank(1.3, Some(1.01 * s.em)).unwrap());
    assert_ne!(narrow, standard);
}

#[test]
fn reject_invalid_boundaries_work_sizes_and_metrics() {
    for p in [
        vec![],
        vec![cut(1, false)],
        vec![cut(1, true)],
        points(2),
        vec![cut(3, true)],
        vec![BreakPoint { next: 0, ..cut(2, true) }],
        vec![BreakPoint { penalty: f64::NAN, ..cut(2, true) }],
    ] {
        assert!(LineSearch::new("𝄞", &p, SETTINGS, width).is_err());
    }
    let p = points(2);
    assert!(LineSearch::new("ab", &p, LineSettings { pitch: 0., ..SETTINGS }, width).is_err());
    for w in [f64::NAN, -1., f64::INFINITY] {
        let mut s = LineSearch::new("ab", &p, SETTINGS, |_| Ok(w)).unwrap();
        assert!(s.rank(1.8, None).is_err());
    }
    for n in [1448, 4097] {
        assert!(matches!(LineSearch::new(&"a".repeat(n), &points(n), SETTINGS, width), Err(Error::Limit(_))));
    }
    assert!(matches!(LineSearch::new(&"x".repeat((4 << 20) + 1), &p, SETTINGS, width), Err(Error::Limit(_))));
}

#[test]
fn cancelled_and_failed_measurement_can_resume() {
    let p = (1..=73).map(|i| cut(i, true)).collect::<Vec<_>>();
    let cancel = CancellationToken::new();
    let count = Cell::new(0);
    let mut search = LineSearch::new(&"x".repeat(p.len()), &p, SETTINGS, |r| {
        count.set(count.get() + 1);
        match count.get() {
            1 => return Err(Error::Layout("retry".into())),
            2 => return Ok(f64::NAN),
            4 => cancel.cancel(),
            _ => {}
        }
        width(r)
    })
    .unwrap();
    for _ in 0..2 {
        assert!(matches!(search.rank(1., None), Err(Error::Layout(_))))
    }
    assert!(matches!(search.rank_with(1., None, &cancel), Err(Error::Cancelled)));
    assert!(count.get() < 73);
    let first = search.rank(1., None).unwrap().to_vec();
    assert_eq!(first[0].lines.len(), 73);
    assert_eq!(count.get(), 76);
    assert!(matches!(search.rank_with(2., None, &cancel), Err(Error::Cancelled)));
    assert_eq!(search.into_ranked(), first);
}
