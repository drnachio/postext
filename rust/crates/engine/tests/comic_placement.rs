use postext_engine::{
    Error, Point, Rect,
    comics::{Direction, lettering::placement::*},
};

fn area(x: f64, y: f64, w: f64, h: f64) -> PanelArea {
    PanelArea::new(1, vec![Point::new(x, y), Point::new(x + w, y), Point::new(x + w, y + h), Point::new(x, y + h)])
}
fn spec() -> OriginSpec {
    OriginSpec { bounds: Rect::new(-8., -6., 16., 12.), em: 10., target: None, effect: false }
}

#[test]
fn live_crop_and_border_are_independent_of_winding() {
    let mut panel = area(-20., 0., 130., 90.);
    panel.limit = Some(Rect::new(0., 2., 94., 80.));
    panel.trim = Some(Rect::new(5., 6., 80., 75.));
    panel.sheet = Some(Rect::new(-1., -2., 103., 91.));
    panel.inset = 8.;
    panel.border = 6.;
    for _ in 0..2 {
        let scene = panel.scene().unwrap();
        assert!(scene.bleeds());
        assert_eq!(scene.edge(), Some(Rect::new(13., 14., 64., 59.)));
        assert_eq!(scene.effect_edge(), panel.sheet);
        assert_eq!(scene.bounds(), Rect::new(8., 10., 78., 64.));
        assert_eq!(scene.position(spec().bounds, Position::BottomEnd, true, None).unwrap(), Point::new(83., 73.));
        assert_eq!(scene.position(spec().bounds, Position::TopStart, false, None).unwrap(), Point::new(16., 16.));
        panel.polygon.reverse();
    }
}

#[test]
fn exact_crossings_are_retained_and_empty_intersections_fall_back() {
    let mut panel = PanelArea::new(0, vec![Point::new(0., 0.), Point::new(30., 15.), Point::new(-30., 15.)]);
    panel.limit = Some(Rect::new(0., 0., 50., 50.));
    let scene = panel.scene().unwrap();
    assert_eq!(scene.live().len(), 4);
    assert_eq!(scene.live()[0], scene.live()[3]);
    panel.limit = Some(Rect::new(200., 500., 100., 99.));
    panel.inset = 35.;
    panel.border = 140.;
    let scene = panel.scene().unwrap();
    assert_eq!(scene.live(), panel.polygon);
    assert_eq!(scene.visible(), scene.live());
    assert_eq!(scene.border(), scene.live());
    assert_eq!(scene.edge(), Some(Rect::new(235., 535., 30., 29.)));
}

#[test]
fn only_different_speakers_with_nearby_faces_share_a_contact() {
    let mut panel = area(0., 0., 200., 200.);
    let person = |name: &str, x: f64, visible| Anchor {
        id: name.into(),
        face: Some(Rect::new(x, 0., 20., 20.)),
        mouth: Point::new(x + 10., 15.),
        head: None,
        visible,
    };
    panel.anchors = vec![
        person("a", 0., true),
        person("b", 25., false),
        person("sfx", 70., true),
        person("c", 105., true),
        person("c", 110., false),
    ];
    panel.soft = ["a", "b", "sfx", "c", "x"]
        .iter()
        .map(|name| Zone { owner: Some((*name).into()), weight: None, bounds: Rect::new(0., 0., 5., 5.) })
        .collect();
    let scene = panel.scene().unwrap();
    assert_eq!(scene.faces().len(), 5);
    assert_eq!(scene.mouths(), [Point::new(10., 15.), Point::new(115., 15.)]);
    assert_eq!(scene.zones().map(|(_, touch)| touch).collect::<Vec<_>>(), [true, true, false, false, false]);
}

#[test]
fn logical_start_is_mirrored_but_the_physical_fraction_is_stable() {
    let mut p = area(0., 0., 96., 80.);
    let check = |p: &PanelArea, x: f64| {
        let scene = p.scene().unwrap();
        let at = |pos, along| scene.position(spec().bounds, pos, false, along).unwrap();
        assert_eq!(at(Position::TopStart, None), Point::new(x, 6.));
        assert_eq!(at(Position::TopEnd, None), Point::new(96. - x, 6.));
        assert_eq!(at(Position::Bottom, None), Point::new(48., 74.));
        assert_eq!(at(Position::TopStart, Some(0.25)), Point::new(28., 6.));
    };
    check(&p, 8.);
    p.direction = Direction::Rtl;
    check(&p, 88.);
    let large = Rect::new(0., 0., 200., 100.);
    assert_eq!(p.scene().unwrap().position(large, Position::TopStart, false, None).unwrap(), Point::new(-504., 400.));
}

#[test]
fn origins_are_stable_across_reuse_and_keep_the_first_subpixel_point() {
    let p = area(0.13, 0.19, 16.12, 12.02);
    let s = p.scene().unwrap();
    let mut buf = OriginBuilder::default();
    let options = buf.generate(&s, spec()).unwrap().to_vec();
    // The middle probe is in the first bin. The last probe at 8.25
    // is an exact half in doubled coordinates and starts a second bin.
    assert_eq!(options, [Point::new(8.13, 6.19), Point::new(8.25, 6.19)]);
    let t = Point::new(1.5, 2.);
    let effect = OriginSpec { target: Some(t), effect: true, ..spec() };
    assert!(buf.generate(&s, effect).unwrap().contains(&t));
    assert!(!buf.generate(&s, OriginSpec { effect: false, ..effect }).unwrap().contains(&t));
    assert_eq!(buf.generate(&s, spec()).unwrap(), options);
}

#[test]
fn corrupt_geometry_and_unbounded_grids_are_reported() {
    let mut p = area(0., 0., 100., 60.);
    p.polygon[1].y = f64::NAN;
    assert!(p.scene().is_err());
    let mut buf = OriginBuilder::default();
    let p = area(1e20, 0., 1e8, 40.);
    let scene = p.scene().unwrap();
    assert!(scene.position(spec().bounds, Position::Bottom, false, Some(-0.2)).is_err());
    assert!(buf.generate(&scene, OriginSpec { em: 0., ..spec() }).is_err());
    assert!(matches!(buf.generate(&scene, spec()), Err(Error::Limit("lettering grid step"))));
    let p = area(0., 0., 1e7, 20.);
    assert!(matches!(buf.generate(&p.scene().unwrap(), spec()), Err(Error::Limit("lettering candidate grid"))));
}

fn square(id: &str) -> Unit<'static> {
    let points = area(-10., -10., 20., 20.).polygon;
    let bounds = Rect::new(-10., -10., 20., 20.);
    let body = Contour { core: points.clone().into(), hull: points.clone().into(), bounds, center: Point::new(0., 0.) };
    let shape = Variant {
        bodies: vec![body],
        bounds,
        samples: vec![Point::new(0., 0.)].into(),
        rim: points.into(),
        turned: false,
        reshaped: false,
        cost: 0.,
    };
    Unit::new(id, 0, postext_engine::comics::Role::Speech, 10., vec![shape])
}

fn pose(x: f64, y: f64) -> Pose {
    Pose { unit: 0, variant: 0, at: Point::new(x, y), level: Level::Strict }
}

#[test]
fn off_panel_voice_traces_a_ray_before_using_the_logical_side() {
    let mut panel = area(0., 0., 120., 80.);
    panel.direction = Direction::Rtl;
    panel.limit = Some(Rect::new(10., 10., 100., 60.));
    let s = panel.scene().unwrap();
    let at = Point::new(60., 40.);
    let target = |toward, side| s.target(Target::OffPanel { toward, side }, at).unwrap().unwrap();
    assert_eq!(target(None, Some(PanelSide::Start)), Point::new(110., 40.));
    assert_eq!(target(Some(at), Some(PanelSide::End)), Point::new(10., 40.));
    assert_eq!(target(Some(Point::new(60., 300.)), Some(PanelSide::End)), Point::new(60., 70.));
    // The page clip leaves the right edge first, then the lower edge.
    // The nearest-edge tie therefore goes to the lower edge in 1.x.
    assert_eq!(s.live()[0], Point::new(110., 10.));
    assert_eq!(target(None, None), Point::new(60., 70.));
    assert!(s.target(Target::Head(0), at).is_err());
}

#[test]
fn authored_target_and_anchor_at_equal_coordinates_have_different_costs() {
    let mut panel = area(0., 0., 160., 170.);
    let mouth = Point::new(80., 50.);
    panel.anchors.push(Anchor {
        id: "me".into(),
        mouth,
        head: None,
        face: Some(Rect::new(68., 32., 24., 24.)),
        visible: true,
    });
    let scene = panel.scene().unwrap();
    let mut items = [square("a")];
    let mut detail = Terms::default();
    let p = pose(80., 100.);
    items[0].target = Target::Point(mouth);
    let authored = scene.contest(&items).unwrap().score(p, &[], Some(&mut detail)).unwrap();
    assert_eq!(detail.get(Term::TailOverFigure), Some(5.));
    items[0].target = Target::Mouth(0);
    let c = scene.contest(&items).unwrap();
    let linked = c.score(p, &[p], Some(&mut detail)).unwrap();
    assert_eq!(detail.get(Term::TailOverFigure), None);
    assert!((authored.soft - linked.soft - 5.).abs() < 1e-12);
    assert_eq!(linked, c.score(p, &[], None).unwrap());
    assert_eq!(c.connector(p).unwrap().unwrap().segment, [Point::new(80., 90.), Point::new(80., 68.)]);
}

#[test]
fn art_relaxation_retains_hard_faces_and_distinguishes_a_zero_from_absence() {
    let mut panel = area(0., 0., 120., 160.);
    let r = Rect::new(20., 20., 20., 20.);
    panel.avoid = vec![Obstacle { bounds: r, guard: false }, Obstacle { bounds: r, guard: true }];
    panel.foreign_art.push(ForeignArt { kind: ArtKind::Face, bounds: r, within: panel.polygon.clone(), under: vec![] });
    panel.soft.push(Zone { owner: None, bounds: Rect::new(36., 25., 10., 7.), weight: None });
    let items = [square("a")];
    let mut detail = Terms::default();
    let p = pose(30., 30.);
    {
        let scene = panel.scene().unwrap();
        let c = scene.contest(&items).unwrap();
        let strict = c.score(p, &[], Some(&mut detail)).unwrap();
        assert_eq!(strict.reasons().collect::<Vec<_>>(), [Reason::Avoid, Reason::Face]);
        assert_eq!(detail.get(Term::Avoid), Some(210.));
        assert_eq!(detail.get(Term::SoftAvoid), Some(0.));
        let relaxed = c.score(Pose { level: Level::Cover, ..p }, &[], Some(&mut detail)).unwrap();
        assert!(relaxed.violates(Reason::Face));
        assert!(!relaxed.violates(Reason::Avoid));
        assert_eq!(relaxed.cover_art, 19.2);
        assert_eq!(relaxed.cover, 25.6);
        assert_eq!(detail.get(Term::Avoid), None);
        assert_eq!(detail.get(Term::CoverAvoid), Some(6.4));
    }
    panel.foreign_art[0].under.push(panel.polygon.clone());
    let scene = panel.scene().unwrap();
    let score = scene.contest(&items).unwrap().score(p, &[], None).unwrap();
    assert!(!score.violates(Reason::Face));
}

#[test]
fn validate_indices_and_do_not_mutate_layout_on_failed_scoring() {
    let panel = area(0., 0., 120., 160.);
    let scene = panel.scene().unwrap();
    let mut units = [square("a"), square("a")];
    assert!(scene.contest(&units).is_err());
    units[1].id = "b".into();
    units[0].target = Target::Mouth(5);
    assert!(scene.contest(&units).is_err());
    units[0].target = Target::None;
    let c = scene.contest(&units).unwrap();
    let p = pose(20., 20.);
    let other = Pose { unit: 1, ..p };
    let reference = c.score(p, &[other], None).unwrap();
    assert_eq!(reference.hard, 252.);
    assert!(c.score(Pose { variant: 1, ..p }, &[], None).is_err());
    assert!(c.score(p, &[Pose { unit: usize::MAX, ..p }], None).is_err());
    assert!(c.score(pose(f64::NAN, 0.), &[], None).is_err());
    assert_eq!(reference, c.score(p, &[p, other], None).unwrap());
    units[0].variants[0].bodies.clear();
    assert!(scene.contest(&units).is_err());
}

#[test]
fn retry_is_deferred_and_becomes_unnecessary_when_the_primary_fits() {
    let p = area(0., 0., 80., 90.);
    let scene = p.scene().unwrap();
    let mut u = square("a");
    let mut impossible = u.variants[0].clone();
    impossible.rim = area(-500., -500., 1000., 1000.).polygon.into();
    impossible.bounds = Rect::new(-500., -500., 1000., 1000.);
    u.variants.insert(0, impossible);
    let mut items = [u];
    let options = SearchOptions { primary: Some(&[1]), ..Default::default() };
    let selected = scene.contest(&items).unwrap().solve(options).unwrap();
    assert!(selected.requested_more);
    assert_eq!(selected.placed[0].variant, 1);
    assert!(selected.conflicts.is_empty());
    items[0].variants.reverse();
    let simple = scene.contest(&items).unwrap().solve(options).unwrap();
    assert!(!simple.requested_more);
    assert_eq!(simple.placed[0].variant, 0);
    assert_eq!(selected.placed[0].at, simple.placed[0].at);
    assert!(selected.evaluations > simple.evaluations);
}

#[test]
fn committed_positions_survive_failed_budget_and_cancellation() {
    let panel = area(0., 0., 220., 100.);
    let scene = panel.scene().unwrap();
    let units = [square("a")];
    let contest = scene.contest(&units).unwrap();
    let first = contest.solve(Default::default()).unwrap();
    let cancelled = postext_engine::CancellationToken::new();
    cancelled.cancel();
    assert!(matches!(
        contest.solve(SearchOptions { cancel: Some(&cancelled), ..Default::default() }),
        Err(Error::Cancelled)
    ));
    let short = SearchOptions { max_evaluations: first.evaluations - 1, ..Default::default() };
    assert!(matches!(contest.solve(short), Err(Error::Limit("lettering evaluations"))));
    assert!(contest.solve(SearchOptions { primary: Some(&[0]), ..Default::default() }).is_err());
    assert!(contest.solve(SearchOptions { primary: Some(&[]), ..Default::default() }).is_err());
    assert_eq!(first, contest.solve(Default::default()).unwrap());
    assert!(contest.uncross(&[], Default::default()).is_err());
}

#[test]
fn same_order_uses_utf16_and_final_diagnostics_refer_to_the_selected_shape() {
    let mut panel = area(0., 0., 100., 100.);
    panel.faces.push(panel.bounds);
    let scene = panel.scene().unwrap();
    // In UTF-16 the leading surrogate sorts before U+E000.
    let mut units = [square("\u{e000}"), square("\u{10000}")];
    for (i, u) in units.iter_mut().enumerate() {
        u.pin = Some(Point::new(25. + i as f64 * 50., 50.));
        u.source = i * 15..i * 15 + 7;
        u.variants[0].reshaped = true;
    }
    let contest = scene.contest(&units).unwrap();
    let result = contest.solve(Default::default()).unwrap();
    assert!(result.requested_more);
    assert_eq!(result.placed.iter().map(|p| p.unit).collect::<Vec<_>>(), [1, 0]);
    assert_eq!(result.conflicts.len(), 2);
    for c in result.conflicts {
        assert_eq!(c.panel, 1);
        assert_eq!(c.source, units[c.unit].source);
        assert_eq!(c.reasons, [Reason::Face]);
        assert_eq!(c.fallbacks, [Fallback::Reshape]);
    }
    assert!(contest.uncross(&[pose(0., 0.), pose(0., 0.)], Default::default()).is_err());
}

#[test]
fn pin_moves_past_a_forbidden_strip_and_free_items_repair_a_crossing() {
    let mut panel = area(0., 0., 600., 360.);
    panel.keep_out.push(Rect::new(190., 0., 20., 360.));
    let mut a = square("a");
    a.pin = Some(Point::new(200., 120.));
    a.em = 26.;
    let scene = panel.scene().unwrap();
    let settled = scene.contest(&[a.clone()]).unwrap().solve(Default::default()).unwrap();
    assert_eq!(settled.placed[0].at, Point::new(179., 120.));
    assert!(settled.conflicts.is_empty());
    a.pin = None;
    a.target = Target::Point(Point::new(480., 300.));
    let mut b = square("b");
    b.order = 1;
    b.em = 26.;
    b.target = Target::Point(Point::new(120., 300.));
    let crossed = [pose(120., 120.), Pose { unit: 1, ..pose(480., 120.) }];
    let items = [a, b];
    let c = scene.contest(&items).unwrap();
    let repaired = c.uncross(&crossed, Default::default()).unwrap();
    assert!(repaired[0].at.x > repaired[1].at.x);
    assert_eq!(repaired, c.uncross(&repaired, Default::default()).unwrap());
}

#[test]
fn empty_contest_has_no_cost_or_work() {
    let panel = area(0., 0., 100., 125.);
    let scene = panel.scene().unwrap();
    let contest = scene.contest(&[]).unwrap();
    let result = contest.solve(Default::default()).unwrap();
    assert_eq!(result.cost, 0.);
    assert_eq!(result.evaluations, 0);
    assert!(result.conflicts.is_empty());
    assert!(result.placed.is_empty());
}
