use postext_engine::{
    Error, Point, Rect,
    math::{Formula, MathFill, MathLayout, MathOptions, MathPart},
    paint::PathElement,
};

fn geometry(tex: &str, display: bool) -> MathLayout {
    Formula::parse(tex, display)
        .unwrap()
        .layout(MathOptions { em: 16., line_height: Some(20.), measure: Some(480.) })
        .unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}");
}

#[test]
fn standalone_boxes_match_the_original_script_and_display_styles() {
    // Independent SVG view boxes from the 1.149.1 controls. No geometry
    // is imported by the native composition path.
    for (tex, display, y, w, h, paths) in [
        (r"\sum\limits_{k=1}^n k", false, -1362.5, 1959.8, 2428.3, 6),
        (r"\sum\nolimits_{i} x", false, -750., 2121.6, 1043.1, 3),
        (r"\bigl\{x\bigr.", false, -849.5, 1155., 1199., 2),
        (r"\left\{x\middle|x>2\right\}", false, -750., 4255.6, 1000., 7),
        (r"\left|\sin\left(x\right)\right|", false, -750., 3300.7, 1000., 8),
        (r"\sqrt[3]{x}", false, -843., 1425., 1060., 4),
        (r"\frac{a}{b}", false, -705.8, 814.1, 1058.6, 3),
        (r"\frac{a}{b}", true, -1117., 969., 1814., 3),
        (r"\binom{n}{k}", false, -849.5, 1340.3, 1202.3, 4),
        (r"\binom{n}{k}", true, -1449.5, 2072., 2399., 4),
        (r"\int_{0}^{1}x^2\,dx", false, -1003.5, 3537.7, 1359.9, 7),
        (r"\vec{F}_0", false, -1083., 1079.6, 1248.6, 3),
        (r"\begin{aligned}a&=b+c\\d&=e-f\end{aligned}", false, -1400., 4101., 2300., 10),
        (r"\text{трение}", false, -448., 3053., 643., 6),
        (r"\cancel{\text{cm}}", false, -715., 1811., 993., 3),
    ] {
        let b = geometry(tex, display);
        assert_eq!(b.view_box, Rect::new(0., y, w, h), "{tex}");
        assert_eq!(b.path_count(), paths, "{tex}");
        let mut count = 0;
        b.paths(|fill, path| {
            assert_eq!(fill, MathFill::Foreground);
            assert!(matches!(path.first(), Some(PathElement::Move(_))));
            assert_eq!(path.last(), Some(&PathElement::Close));
            count += 1;
        });
        assert_eq!(count, paths);
    }
}

#[test]
fn line_cap_is_uniform_and_does_not_change_the_source_ink() {
    let tex = r"\int_{0}^{1}x^2\,dx";
    let f = Formula::parse(tex, false).unwrap();
    let natural = f.layout(MathOptions::new(16.)).unwrap();
    let short = geometry(tex, false);
    near(short.height(), 20.);
    near(short.width, 52.024699382515436);
    near(short.depth, 5.238869028274294);
    near(short.width, natural.width * short.scale);
    assert_eq!(short.view_box, natural.view_box);
    let shown = geometry(tex, true);
    assert_eq!(shown.scale, 1.);
    assert!(shown.height() > 20.);
}

#[test]
fn tags_keep_a_right_edge_and_never_leak_state() {
    let f = Formula::parse(r"x\label{eq:x}\tag{1}", true).unwrap();
    let sizes = |width| f.layout(MathOptions { em: 16., measure: Some(width), line_height: None }).unwrap();
    let a = sizes(480.);
    let b = sizes(600.);
    assert_eq!(a.view_box, Rect::new(0., 0., 480., 15.996864));
    let starts = |l: &MathLayout| {
        let mut result = vec![];
        l.paths(|_, p| {
            if let PathElement::Move(point) = p[0] {
                result.push(point)
            }
        });
        result
    };
    let (a1, b1) = (starts(&a), starts(&b));
    near(b1[0].x - a1[0].x, 60.);
    near(b1[1].x - a1[1].x, 120.);
    assert!(sizes(5.).width > 60.);
    assert_eq!(a, sizes(480.));
    assert_eq!(a, geometry(f.tex(), true));
}

#[test]
fn greek_text_fallback_is_distinct_from_math_and_unknown_macros() {
    let b = geometry(r"\text{π}+\text{ü}", false);
    assert_eq!(b.path_count(), 1);
    let t: Vec<_> = b.fallback_text().collect();
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].origin, Point::ZERO);
    assert_eq!(t[0].scalar, 'π');
    assert_eq!(t[1].scalar, 'ü');
    assert_eq!(t[0].em, 1000.);
    assert_eq!(t[0].variant, "normal");
    let mut order = String::new();
    b.visit(|part| {
        assert_eq!(part.fill(), MathFill::Foreground);
        match part {
            MathPart::Text(c) => order.push(c.scalar),
            MathPart::Contours(_, path) => {
                assert!(!path.is_empty());
                order.push('+');
            }
        }
        Ok::<_, ()>(())
    })
    .unwrap();
    assert_eq!(order, "π+ü");
    order.clear();
    let stopped = b.visit(|part| match part {
        MathPart::Contours(_, _) => Err("stop"),
        MathPart::Text(c) => {
            order.push(c.scalar);
            Ok(())
        }
    });
    assert_eq!(stopped, Err("stop"));
    assert_eq!(order, "π");
    let g = geometry(r"\pi", false);
    assert_eq!(g.fallback_text().count(), 0);
    assert_eq!(g.path_count(), 1);
    let unknown = Formula::inspect(r"\unknown", false).unwrap();
    let b = unknown.layout(MathOptions::new(12.)).unwrap();
    assert!(!unknown.unknown_macros().is_empty());
    b.paths(|fill, _| assert_eq!(fill, MathFill::Error));
}

#[test]
fn invalid_options_do_not_produce_nonfinite_paint() {
    let f = Formula::parse("x", false).unwrap();
    for x in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(matches!(f.layout(MathOptions::new(x)), Err(Error::Layout(_))));
    }
    for x in [-1., f64::INFINITY, f64::NAN] {
        assert!(f.layout(MathOptions { em: 12., measure: Some(x), line_height: None }).is_err());
        assert!(f.layout(MathOptions { em: 12., measure: None, line_height: Some(x) }).is_err());
    }
}

#[test]
fn nesting_keeps_ink_bounded_and_layout_replayable() {
    for tex in [
        r"\sqrt{\sqrt{\frac{1}{\frac{2}{3}}}}",
        r"\left\{\begin{matrix} x\\ y\\ z\\ w\end{matrix}\right.",
        r"\overbrace{a+b+c}^{n}",
        r"\underbrace{abcde}_{\text{caption}}",
        r"\left[\frac{\frac{x}{y}}{\sqrt{\frac{z}{y}}}\right]",
        r"\begin{array}{l} \{ \begin{array}{l} a\\ xxxxxxxxx \end{array} \\ \{a \end{array}",
    ] {
        for em in [8., 11.25, 16., 100. / 3., 72.] {
            for display in [false, true] {
                let f = Formula::parse(tex, display).unwrap();
                let a = f.layout(MathOptions::new(em)).unwrap();
                let b = f.clone().layout(MathOptions::new(em)).unwrap();
                assert_eq!(a, b);
                assert!(a.width.is_finite() && a.width > 0.);
                assert!(a.height().is_finite() && a.height() > 0.);
                assert!((1..80).contains(&a.path_count()));
            }
        }
    }
}

#[test]
fn full_width_alignments_fill_the_display_measure_without_losing_rows() {
    for tex in [
        r"\begin{multline}a\\b\\c\end{multline}",
        r"\begin{multline*}a\\b\\c\end{multline*}",
        r"\begin{multline}a\\b\\c\tag{7}\end{multline}",
        r"\begin{flalign}a&=b&c&=d\\e&=f&g&=h\end{flalign}",
        r"\begin{flalign*}a&=b&c&=d\\e&=f&g&=h\end{flalign*}",
        r"\begin{flalign}a&=b&c&=d\\e&=f&g&=h\tag{7}\end{flalign}",
        r"\begin{xalignat}{2}a&=b&c&=d\\e&=f&g&=h\end{xalignat}",
        r"\begin{xxalignat}{2}a&=b&c&=d\\e&=f&g&=h\end{xxalignat}",
    ] {
        let f = Formula::parse(tex, true).unwrap();
        let unconstrained = f.layout(MathOptions::new(16.)).unwrap();
        assert!(unconstrained.width > 1279., "{tex}");
        for (em, width) in [(16., 239.57), (16., 480.), (12., 1372.75)] {
            let b = f.layout(MathOptions { em, line_height: None, measure: Some(width) }).unwrap();
            assert!((b.width - width).abs() < 1e-8, "{tex} {em} {width} got {}", b.width);
            assert_eq!(b.path_count(), unconstrained.path_count(), "{tex}");
            if tex == r"\begin{multline}a\\b\\c\end{multline}" {
                // Three glyphs, at the left, centre and right of the actual column.
                let mut x = Vec::new();
                b.paths(|_, p| {
                    let PathElement::Move(a) = p[0] else { panic!("no glyph start") };
                    x.push((a.x - b.view_box.x) / b.view_box.width);
                });
                assert_eq!(x.len(), 3);
                assert!((0.0..0.2).contains(&x[0]) && (0.4..0.6).contains(&x[1]) && (0.8..1.).contains(&x[2]), "{x:?}");
            }
        }
    }
}

#[test]
fn a_percent_width_does_not_scale_down_the_contents_or_stretch_an_ordinary_row() {
    let limits = MathOptions { em: 16., line_height: None, measure: Some(200.) };
    let wide = Formula::parse(&format!(r"\begin{{multline}}{}\\b\end{{multline}}", "a".repeat(80)), true).unwrap();
    let boxx = wide.layout(limits).unwrap();
    assert!(boxx.width > 500.);
    assert_eq!(boxx.scale, 1.);
    for tex in [
        r"\begin{flalign}a&=b\end{flalign}",
        r"\begin{alignat}{2}x&=y&z&=t\end{alignat}",
        r"\begin{matrix}a\\b\end{matrix}",
    ] {
        let f = Formula::parse(tex, true).unwrap();
        assert_eq!(f.layout(limits).unwrap(), f.layout(MathOptions::new(16.)).unwrap(), "{tex}");
    }
}
