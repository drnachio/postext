//! Public, in-process balloon geometry. Inputs in document pixels.
use postext_engine::{
    Error,
    PathElement::*,
    Point, Rect,
    comics::{Placement, lettering::*},
};
use std::sync::Arc;

const INK: [Rect; 3] = [Rect::new(-8., -14., 16., 8.), Rect::new(-26., -4., 52., 8.), Rect::new(-12., 6., 24., 8.)];

fn outline(shape: BodyKind) -> Outline {
    Outline { shape, padding: 7., ..Default::default() }
}

#[test]
fn language_changes_affect_ink_policy_and_size_independently() {
    let mut prefs = Presets::new(12., " ZH_hant ");
    prefs.family = Some("Custom");
    let [base, thought, mut whisper, shout, _, _, caption, note, sfx] = prefs.styles().unwrap();
    assert_eq!(base.family.as_ref(), "Custom");
    assert_eq!(base.max_column_chars, 9);
    assert_eq!(base.line_height, 1.5);
    assert!(!base.policy("zh", true).uppercase);
    assert_eq!(thought.italic, Some(false));
    assert!(thought.head);
    assert_eq!(whisper.dashes().as_deref(), Some([3. * base.stroke_width, 2. * base.stroke_width].as_slice()));
    whisper.dash = Some(Dash::Pattern(Arc::new([])));
    assert!(whisper.dashes().is_none());
    let custom: Arc<[f64]> = Arc::new([2., 4., 5.]);
    whisper.dash = Some(Dash::Pattern(custom.clone()));
    assert!(Arc::ptr_eq(&whisper.dashes().unwrap(), &custom));
    assert_eq!(shout.tail.kind, TailKind::Wedge);
    assert_eq!(caption.position, Some(Placement::Keyword("top-start")));
    assert_eq!(note.position, Some(Placement::Keyword("bottom-end")));
    assert_eq!(sfx.size, 36.);
    assert_eq!(Presets::new(12., "ar").styles().unwrap()[0].line_height, 1.45);
    assert!(Presets::new(12., "en").styles().unwrap()[0].policy("en", false).uppercase);
    assert!(Presets::new(f64::NAN, "es").styles().is_err());
}

#[test]
fn all_contours_reuse_scratch_without_borrowing_it() {
    use BodyKind::*;
    let mut builder = BodyBuilder::default();
    for kind in [Oval, Rounded, Rectangle, None, Cloud, Burst, Wavy, Electric] {
        let mut style = outline(kind);
        style.halo = 2.;
        style.wobble = 0.075;
        let a = builder.build(&INK, 12., style, "Joe🌘").unwrap();
        let other = builder.build(&INK, 12., style, "Joe🌗").unwrap();
        assert_eq!(a, Body::build(&INK, 12., style, "Joe🌘").unwrap());
        assert_eq!(a != other, matches!(kind, Oval | Cloud | Burst));
        assert_eq!(a.is_star(), kind == Burst);
        assert_eq!(a.ink(), Rect::new(-26., -14., 52., 28.));
        assert!(a.bounds().contains(a.center()));
        if kind == None {
            assert!(a.path().is_empty());
            assert_eq!(a.bounds(), a.ink().expand(2.));
        } else {
            assert!(matches!(a.path().first(), Some(Move(_))));
            assert_eq!(a.path().last(), Some(&Close));
        }
        let same = matches!(kind, Rectangle | Rounded | None | Oval);
        assert_eq!(std::ptr::eq(a.hull(), a.core()), same);
        let shift = Point::new(-17.125, 92.);
        let b = a.clone().translated(shift).unwrap();
        assert_eq!(b.bounds(), a.bounds().translate(shift));
        assert_eq!(b.ink(), a.ink().translate(shift));
        assert_eq!(b.center(), a.center() + shift);
        assert_eq!(b.axes(), a.axes());
        for (u, v) in [(a.core(), b.core()), (a.hull(), b.hull())] {
            assert!(u.iter().zip(v).all(|(&x, &y)| x + shift == y))
        }
    }
}

#[test]
fn the_side_of_the_half_perimeter_vertex_matches_the_original_path() {
    let ink = [
        Rect::new(-30.59375, -12.375, 80.4375, 17.745),
        Rect::new(-79.34375, 12., 177.9375, 17.745),
        Rect::new(-40.34375, 36.375, 99.9375, 17.745),
        Rect::new(-1.34375, 60.75, 21.9375, 17.745),
        Rect::new(-50.09375, 85.125, 119.4375, 17.745),
    ];
    let style = Outline { padding: 0.8 * 19.5, roundness: Some(1.8), ..outline(BodyKind::Electric) };
    let b = Body::build(&ink, 19.5, style, "Ada 🌘 星/4/electric").unwrap();
    assert_eq!(b.hull().len(), 74);
    assert_eq!(b.hull()[37], Point::new(-114.75397563582254, 44.94461019139415));
    assert!(path_data(b.path()).contains("L-114.75 44.94L"));
}

#[test]
fn unpainted_reserves_radii_rounding_ties_and_reusable_output() {
    let mut style = outline(BodyKind::Rounded);
    style.radius = Some(1e8);
    let b = Body::build(&INK, 12., style, "").unwrap();
    assert_eq!(b.path().first(), Some(&Move(Point::new(-12., -21.))));
    let mut out = "d=\"".to_string();
    append_path(
        &mut out,
        &[
            Move(Point::new(-0.125, 0.125)),
            Line(Point::new(-0., -0.002)),
            Quad(Point::new(0.1, 2.01), Point::new(-8., 7.)),
            Close,
        ],
    );
    assert_eq!(out, "d=\"M-0.12 0.13L0 0Q0.1 2.01 -8 7Z");
}

fn face_body() -> Body {
    Body::build(&INK, 12., outline(BodyKind::Oval), "A").unwrap()
}
fn line(kind: TailKind) -> TailStyle {
    TailStyle { kind, width: 12., ..Default::default() }
}

#[test]
fn faces_shorten_tails_and_off_panel_speakers_reach_the_border() {
    let b = face_body();
    let target = Point::new(120., 0.);
    let opts =
        TailOptions { stroke_width: 1.2, bend: -1., face: Some(Rect::new(73., -10., 30., 20.)), ..Default::default() };
    assert!(b.exit(b.center()).is_none());
    let exit = b.exit(target).unwrap();
    assert!(exit.normal.x > 0.9);
    assert_eq!(exit.point.y, 0.);
    for kind in [TailKind::Curved, TailKind::Wedge, TailKind::Zigzag] {
        let t = b.tail(target, line(kind), opts).unwrap().unwrap();
        assert_eq!(t.base, exit.point);
        // The original subtracts the clearance from the ray length,
        // then adds the exit point. Flattening to 73 - 0.35 em loses one bit.
        assert_eq!(t.tip, Point::new(68.80000000000001, 0.));
        assert_eq!(t.path.last(), Some(&Close));
        assert!(t.body.is_none());
        let far = b.tail(target, line(kind), TailOptions { off_panel: true, ..opts }).unwrap().unwrap();
        assert_eq!(far.tip, target);
        assert!(b.tail(Point::new(5., 0.), line(kind), opts).unwrap().is_none());
    }
    let bubbles = b.tail(target, line(TailKind::Bubbles), opts).unwrap().unwrap();
    assert_eq!(bubbles.path.iter().filter(|&&cmd| cmd == Close).count(), 3);
    assert!(b.tail(target, line(TailKind::None), opts).unwrap().is_none());
    assert_eq!(line(TailKind::Curved).length(400., 12., false), 370.);
    assert_eq!(line(TailKind::Curved).length(3., 12., false), 0.);
}

#[test]
fn growing_a_tail_only_substitutes_the_selected_peak() {
    let shape = Outline { burst_points: Some(12.5), ..outline(BodyKind::Burst) };
    let b = Body::build(&INK, 12., shape, "burst").unwrap();
    assert_eq!(b.hull().len(), 26);
    let initial = b.path().to_vec();
    for i in 0..13 {
        let target = b.hull()[i * 2 + 1];
        let target = Point::new(target.x * 5., target.y * 5.);
        for kind in [TailKind::Wedge, TailKind::Curved] {
            let t = b.tail(target, line(kind), TailOptions { bend: 1., ..Default::default() }).unwrap().unwrap();
            let outline = t.body.unwrap();
            assert_eq!(outline.len() + 1, initial.len());
            assert_eq!(t.path.len(), 4);
            assert_eq!(matches!(t.path[1], Cubic(..)), kind == TailKind::Curved);
            assert_eq!(b.path(), initial);
        }
    }
}

#[test]
fn necks_join_the_cores_and_reject_concentric_bodies() {
    let a = face_body();
    let b = a.clone().translated(Point::new(95., 11.)).unwrap();
    assert!(a.neck(&a, 1.).unwrap().is_empty());
    let neck = a.neck(&b, 1.).unwrap();
    assert_eq!(neck.len(), 11);
    assert!(matches!(neck[0],Move(p) if a.bounds().contains(p)));
    assert!(matches!(neck[5],Line(p) if b.bounds().contains(p)));
}

#[test]
fn malformed_geometry_and_excessive_samples_are_fallible() {
    let mut style = outline(BodyKind::Wavy);
    assert!(Body::build(&[], 12., style, "").is_err());
    for x in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(Body::build(&INK, x, style, "").is_err());
    }
    assert!(Body::build(&[Rect::new(0., 0., -1., 4.)], 12., style, "").is_err());
    assert!(matches!(Body::build(&INK, 1e-12, style, ""), Err(Error::Limit(_))));
    style.shape = BodyKind::Burst;
    style.burst_points = Some(f64::MAX);
    assert!(matches!(Body::build(&INK, 12., style, ""), Err(Error::Limit(_))));
    assert!(fit_superellipse(&[Point::ZERO], Point::ZERO, f64::NAN).is_err());
    let b = face_body();
    assert!(b.neck(&b, -1.).is_err());
    let target = Point::new(f64::INFINITY, 0.);
    assert!(b.tail(target, line(TailKind::Curved), TailOptions::default()).is_err());
    assert!(b.translated(target).is_err());
}
