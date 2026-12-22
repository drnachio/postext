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
