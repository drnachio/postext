use super::super::units::CjkSpanIn;
use super::*;

fn entry(i: usize, base: f64, reading: f64) -> Base {
    Base {
        start: i as u32,
        width: base,
        graphemes: 1,
        edges: ['本' as u32; 2],
        reading,
        count: (reading / 10.).max(1.) as u32,
        em: 10.,
        side: Side::Over,
        zhuyin: false,
        jis: Some(Jis { align: Align::Jis, overhang: Overhang::Kana, word: 1 }),
    }
}

fn unit(b: &Base) -> CjkUnit {
    let s = CjkSpanIn {
        start: b.start,
        len: 1,
        font_slot: 0,
        bold: false,
        italic: false,
        caption_label: false,
        inserted: false,
        orient: 0,
        style_key: 0,
    };
    b.unit(&s, b.start as usize, true, 0).unwrap()
}

fn width(p: &[Placement]) -> f64 {
    p.iter().map(|p| p.width).sum()
}

#[test]
fn grouping_can_borrow_space_from_the_adjacent_base_but_not_across_a_line_edge() {
    let bases = [entry(0, 20., 10.), entry(1, 20., 30.)];
    let mut units = bases.map(|b| unit(&b));
    let plan = Plan::new(&bases, &mut units, &[0x5148, 0x751f]).unwrap();
    let mut together = vec![];
    plan.line(&mut units.clone(), &mut together).unwrap();
    assert_eq!(width(&together), 40.);
    assert_eq!(together[1].dx, -10.);
    assert_eq!(units[1].place[0], 10.);
    let mut apart = vec![];
    plan.line(&mut units[..1], &mut apart).unwrap();
    plan.line(&mut units[1..], &mut apart).unwrap();
    assert_eq!(width(&apart), 50.);
    assert_eq!(apart[1].dx, 0.);
    assert_eq!(apart[1].inset, 5.);
}

#[test]
fn put_extra_advance_between_the_right_glyphs() {
    let mut b = entry(0, 40., 60.);
    b.graphemes = 2;
    let mut p = [Placement::default()];
    jis::layout(&[b], Align::Jis, Allow::default(), &mut p);
    assert_eq!((p[0].inset, p[0].tracking, p[0].gap), (5., 10., 0.));
    b.reading = 20.;
    b.count = 2;
    jis::layout(&[b], Align::Jis, Allow::default(), &mut p);
    assert_eq!((p[0].dx, p[0].gap, p[0].tracking), (5., 10., 0.));
    jis::layout(&[b], Align::Start, Allow::default(), &mut p);
    assert_eq!((p[0].dx, p[0].gap), (0., 0.));
}

#[test]
fn linear_edge_growth_matches_full_recomposition_of_every_prefix_and_suffix() {
    let mut seed = 10u32;
    let mut draw = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(seed >> 28) * 2.5
    };
    for n in 1..=15 {
        for _ in 0..47 {
            let bases: Vec<_> = (0..n).map(|i| entry(i, 5. + draw(), 5. + draw())).collect();
            let allow = Allow { start: draw().min(10.), end: draw().min(10.) };
            for align in [Align::Center, Align::Jis, Align::Start] {
                let mut placed = vec![Placement::default(); n];
                let mut relaid = placed.clone();
                let mut units = bases.iter().map(unit).collect::<Vec<_>>();
                jis::layout(&bases, align, allow, &mut placed);
                jis::growth(&bases, align, allow, &placed, &mut units);
                for i in 0..n {
                    jis::layout(&bases[i..], align, Allow { start: 0., ..allow }, &mut relaid[i..]);
                    let lead = (width(&relaid[i..]) - width(&placed[i..])).max(0.);
                    jis::layout(&bases[..=i], align, Allow { end: 0., ..allow }, &mut relaid[..=i]);
                    let tail = (width(&relaid[..=i]) - width(&placed[..=i])).max(0.);
                    for (expected, calculated) in [lead, tail].into_iter().zip(units[i].place) {
                        assert!(
                            (expected - calculated).abs() < EPS,
                            "{n} {i} {align:?} {allow:?} expected {expected} got {calculated} {bases:?}"
                        );
                    }
                }
            }
        }
    }
}
