//! Unit axis mappings change the origin while preserving the original
//! dimensions (or exchanging them for vertical writing).
use postext_engine::{Point, Rect, Transform};

#[test]
fn mirrored_fractional_lines_retain_the_stored_width() {
    let line = Rect::new(380. - 78.29, 20., 78.29, 12.);
    let mirror = Transform([-1., 0., 0., 1., 400., 0.]);
    assert_eq!(mirror.bounds(line), Rect::new(20., 20., 78.29, 12.));
}

#[test]
fn signed_unit_axes_preserve_extents_even_if_the_opposite_corner_rounds_to_the_origin() {
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            for turn in [false, true] {
                for offset in [0., 29., -0.125, 1e16] {
                    let t = if turn {
                        Transform([0., y, x, 0., offset, -offset])
                    } else {
                        Transform([x, 0., 0., y, offset, -offset])
                    };
                    for (w, h) in [(0., 0.), (0., 2.3), (78.29, 0.), (0.001, 0.125), (16.287, 129.375)] {
                        let r = Rect::new(13.45, 0.1, w, h);
                        let a = t.apply(r.origin());
                        let b = t.apply(Point::new(r.right(), r.bottom()));
                        let (width, height) = if turn { (h, w) } else { (w, h) };
                        let result = t.bounds(r);
                        assert_eq!(result, Rect::new(a.x.min(b.x), a.y.min(b.y), width, height), "{r:?} under {t:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn negative_dimensions_and_shears_still_use_all_corners() {
    let mirror = Transform([-1., 0., 0., 1., 90., 4.]);
    assert_eq!(mirror.bounds(Rect::new(20., 8., -6., -3.)), Rect::new(70., 9., 6., 3.));
    let shear = Transform([-1., 0.5, -0.5, 1., 90., 4.]);
    assert_eq!(shear.bounds(Rect::new(20., 8., 6., 4.)), Rect::new(58., 22., 8., 7.));
    let scaled = Transform::scale(-2., -3.);
    assert_eq!(scaled.bounds(Rect::new(20., 8., 6., 4.)), Rect::new(-52., -36., 12., 12.));
}
