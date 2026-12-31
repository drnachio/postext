//! Formulas against the answers of Postext 1.x, which sets them with
//! MathJax: MathML, size, drawing and Word equation.
//! migration/math-parity.mjs writes the reference.
use postext_engine::{
    Error,
    math::{Formula, MathOptions},
    paint::PathElement,
};
use serde_json::Value;

const REFERENCE: &str = include_str!("math_reference/formulas.ndjson");

/// Drawn otherwise on purpose. 1.x loses the borders written as CSS, moves
/// a root with a long index out of its box and cannot draw a tip.
fn redrawn(tex: &str) -> bool {
    [r"\fcolorbox", "border:", "bracket", r"\sqrt[abcdef]", r"\mathtip"].iter().any(|s| tex.contains(s))
}
/// 1.x counts the sequents of a hidden copy more than once and leaves empty
/// spaces in it. What shows is the same.
fn hidden_copy(tex: &str) -> bool {
    tex.contains("empheq") && tex.contains(r"\fCenter")
}
fn cases() -> impl Iterator<Item = (String, bool, Vec<Value>)> {
    REFERENCE.lines().map(|l| {
        let mut v: Vec<Value> = serde_json::from_str(l).unwrap();
        let rest = v.split_off(2);
        (v[0].as_str().unwrap().to_owned(), v[1] == 1, rest)
    })
}
fn ink(f: &Formula) -> Option<([f64; 3], [f64; 3])> {
    ink_at(f, Some(480.))
}
fn ink_at(f: &Formula, measure: Option<f64>) -> Option<([f64; 3], [f64; 3])> {
    let options = MathOptions { em: 16., line_height: Some(20.), measure };
    let b = f.layout(options).ok()?;
    let (mut n, mut sum) = (0, [0.; 2]);
    b.paths(|_, path| {
        for e in path {
            n += 1;
            let points = match *e {
                PathElement::Move(p) | PathElement::Line(p) => vec![p],
                PathElement::Quad(a, b) => vec![a, b],
                PathElement::Cubic(a, b, c) => vec![a, b, c],
                PathElement::Close => vec![],
            };
            for p in points {
                sum[0] += p.x;
                sum[1] += p.y
            }
        }
    });
    Some(([b.width, b.ascent, b.depth], [f64::from(n), sum[0], sum[1]]))
}

#[test]
fn formulas_have_the_mathml_size_and_ink_of_the_reference() {
    let mut wrong = vec![];
    let (mut same, mut refused) = (0, 0);
    for (tex, display, want) in cases() {
        let Some(mathml) = want.first() else {
            refused += 1;
            if Formula::parse(&tex, display).is_ok() {
                wrong.push(format!("{tex}: read here only"))
            }
            continue;
        };
        let f = match Formula::inspect(&tex, display) {
            Ok(f) => f,
            Err(e) => {
                wrong.push(format!("{tex}: {e}"));
                continue;
            }
        };
        let all = f.mathml();
        let own = all.split_once("<semantics>").unwrap().1.split_once("<annotation ").unwrap().0;
        if own != mathml.as_str().unwrap() && !hidden_copy(&tex) {
            wrong.push(format!("{tex}\n  {own}\n  {mathml}"));
            continue;
        }
        assert_eq!(serde_json::json!(f.labels()), want[1], "{tex}");
        assert_eq!(serde_json::json!(f.unknown_macros()), want[2], "{tex}");
        if redrawn(&tex) {
            assert!(ink(&f).is_some(), "{tex}");
            continue;
        }
        let number = |v: &Value| [0, 1, 2].map(|i| v[i].as_f64().unwrap());
        let (a, b) = (number(&want[3]), number(&want[4]));
        let measured = ink(&f).unwrap();
        let (size, sums) = if display && tex == r"\begin{multline}a+b\\+c\\+d\end{multline}" {
            // #2781. 1.x substituted 80 em for the requested 480 px.
            // Compare that exact geometry without a column constraint.
            // With a column, keep every path and vertical coordinate.
            let (now, paths) = measured;
            assert_eq!(now[0], 480.);
            assert!(a[0] > 1279.);
            assert!(now[1..].iter().zip(&a[1..]).all(|(x, y)| (x - y).abs() < 1e-5));
            assert_eq!(paths[0], b[0]);
            assert!((paths[2] - b[2]).abs() < 1e-5);
            ink_at(&f, None).unwrap()
        } else {
            measured
        };
        // A thousandth of an em for each point, and nothing for the size.
        let near = size.iter().zip(a).all(|(x, y)| (x - y).abs() < 1e-5)
            && sums[0] == b[0]
            && sums.iter().zip(b).all(|(x, y)| (x - y).abs() <= 0.001 * b[0].max(1.));
        if near { same += 1 } else { wrong.push(format!("{tex} {display}: {size:?} {a:?} {sums:?} {b:?}")) }
    }
    assert!(wrong.is_empty(), "{} differ\n{}", wrong.len(), wrong.join("\n"));
    assert!(same > 780 && refused > 10, "{same} {refused}");
}

#[cfg(feature = "publication")]
#[test]
fn word_equations_are_those_of_the_reference() {
    use postext_engine::publication::word::tex_to_omml;
    let hash = |s: &str| {
        let step = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        format!("{:x}", s.bytes().fold(0xcbf2_9ce4_8422_2325, step))
    };
    let (mut same, mut wrong) = (0, vec![]);
    for (tex, display, want) in cases() {
        let Some(want) = want.get(5) else { continue };
        match tex_to_omml(&tex, display, 22) {
            Ok(xml) => {
                if Some(&*hash(&xml.replace("&quot;", "\""))) == want.as_str() {
                    same += 1
                } else {
                    wrong.push(format!("{tex} {display}\n{xml}"))
                }
            }
            Err(e) => assert!(want.is_null(), "{tex}: {e}"),
        }
    }
    assert!(wrong.is_empty(), "{} differ\n{}", wrong.len(), wrong.join("\n"));
    assert!(same > 700, "{same}");
}

#[test]
fn unusual_input_keeps_its_source_or_says_why_not() {
    // Every pair of pieces, so that no command is met in an unknown state.
    let pieces = [
        "{",
        "}",
        "[",
        "]",
        "&",
        r"\\",
        "^",
        "_",
        "'",
        "$",
        "#1",
        "%",
        r"\left(",
        r"\right)",
        r"\middle|",
        r"\over",
        r"\atop",
        r"\limits",
        r"\frac",
        r"\sqrt",
        r"\ce{",
        r"\pu{",
        r"\text{",
        r"\color{red}",
        r"\begin{align}",
        r"\end{align}",
        r"\hline",
        r"\tag{1}",
        r"\def\a#1{",
        r"\a",
        r"\newcommand{\b}[1]{\b#1}",
        r"\b",
        r"\mathbf",
        r"\operatorname",
        "->",
        "=",
        "(",
        "é",
        "字",
        "\u{301}",
        " ",
        "1.5",
        r"\foo",
        r"\genfrac",
        r"\prescript",
    ];
    for a in pieces {
        for b in pieces {
            for tex in [format!("{a}{b}"), format!("x{a}{b}y}}"), format!(r"\ce{{A{a}{b}}}")] {
                match Formula::inspect(&tex, true) {
                    Ok(f) => {
                        assert_eq!(f.tex(), tex);
                        ink(&f);
                    }
                    Err(Error::Unsupported(why)) => assert!(why.starts_with("TeX "), "{why}"),
                    Err(e) => assert!(matches!(e, Error::Limit(_)), "{e}"),
                }
            }
        }
    }
}

#[test]
fn a_formula_keeps_the_colours_it_asks_for() {
    use postext_engine::math::MathFill;
    let fills = |tex: &str| {
        let mut all = vec![];
        let f = Formula::parse(tex, false).unwrap();
        f.layout(MathOptions { em: 16., line_height: None, measure: None }).unwrap().paths(|fill, _| all.push(fill));
        all
    };
    assert_eq!(fills(r"x\color{red}{y}"), [MathFill::Foreground, MathFill::Rgb([255, 0, 0])]);
    assert_eq!(fills(r"\textcolor[RGB]{1,2,3}{y}z"), [MathFill::Rgb([1, 2, 3]), MathFill::Foreground]);
    // The box is under its contents.
    assert_eq!(fills(r"\colorbox{yellow}{y}"), [MathFill::Rgb([255, 255, 0]), MathFill::Foreground]);
}
