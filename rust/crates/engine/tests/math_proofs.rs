//! Proof trees beyond the cases of math_reference: what 1.x cannot set, the
//! limits, and the outputs that take no picture of the tree.
use postext_engine::{
    Error,
    math::{Formula, MathOptions},
};

fn tree(body: &str) -> String {
    format!(r"\begin{{prooftree}}{body}\end{{prooftree}}")
}
fn chain(n: usize) -> String {
    tree(&format!(r"\AxiomC{{$A$}}{}", r"\UnaryInfC{$B$}".repeat(n)))
}
fn width(tex: &str) -> f64 {
    Formula::parse(tex, true).unwrap().layout(MathOptions::new(10.)).unwrap().width
}

#[test]
fn a_sequent_without_an_inference_is_set() {
    // 1.x looks for the inference around it and stops with an error.
    let lone = width(&tree(r"\Axiom$A\fCenter\vdash B$"));
    let under = width(&tree(r"\Axiom$A\fCenter\vdash B$\UnaryInf$A\fCenter\vdash B$"));
    assert!((lone - under).abs() < 1e-9, "{lone} {under}");
}

#[test]
fn a_line_is_as_wide_as_the_conclusions_above_it() {
    // The wide axioms hang over the line on both sides and move nothing.
    let wide = r"\AxiomC{$A+B+C+D+E+F$}\UnaryInfC{$x$}";
    let f = Formula::parse(&tree(&format!(r"{wide}{wide}\BinaryInfC{{$y$}}")), true).unwrap();
    let all = f.mathml();
    let gaps: Vec<&str> = all.split("<mspace width=\"").skip(1).filter_map(|s| s.split('"').next()).collect();
    let shift = gaps.iter().find(|g| g.starts_with('-')).unwrap();
    assert!(gaps.contains(&&shift[1..]), "{gaps:?}");
    assert!(all.contains("bspr_inference:2;bspr_proof:true"));
}

#[test]
fn a_tree_keeps_its_shape_in_another_size() {
    // 1.x leaves the spaces between the parts in the main size, so the
    // premises move away from their lines.
    let label = r"\RightLabel{$\wedge$}\BinaryInfC{$X$}\UnaryInfC{$Y+Z+W+V+U$}";
    let tex = tree(&format!(r"\AxiomC{{$A$}}\AxiomC{{$B+C+D$}}{label}"));
    for (size, by) in [(r"\Large", 1.44), (r"\tiny", 0.5)] {
        let ratio = width(&format!("{size} {tex}")) / width(&tex);
        assert!((ratio - by).abs() < 0.001, "{size} {ratio}");
    }
}

#[test]
fn labels_leave_room_for_fewer_inferences() {
    // Near the limit of depth a formula needs more than the 2 MB of a test
    // thread, in a build without optimization.
    let read = |n: usize| {
        let step = r"\LeftLabel{l}\RightLabel{$r$}\UnaryInfC{$B$}";
        let f = Formula::parse(&tree(&format!(r"\AxiomC{{$A$}}{}", step.repeat(n))), true)?;
        f.layout(MathOptions::new(10.)).map(|b| b.width)
    };
    let run = move || (read(18), read(22));
    let (fits, refused) = std::thread::Builder::new().stack_size(8 << 20).spawn(run).unwrap().join().unwrap();
    assert!(fits.unwrap() > 0.);
    assert!(matches!(refused, Err(Error::Limit(_))));
}

#[test]
fn damaged_and_deep_trees_end_with_a_reason() {
    for n in [1, 5, 10] {
        assert!(width(&chain(n)) > 0.)
    }
    // The deepest tree within the limits of a formula.
    assert!(Formula::parse(&chain(21), true).is_ok());
    assert!(matches!(Formula::parse(&chain(22), true), Err(Error::Limit(_))));
    let nested = |n: usize| format!("{}{}", r"\begin{prooftree}".repeat(n), r"\end{prooftree}".repeat(n));
    let wide = |n: usize| tree(&format!(r"{}\QuinaryInfC{{$B$}}", r"\AxiomC{$A$}".repeat(n)));
    let inside = (0..40).fold("A".to_owned(), |s, _| tree(&format!(r"\AxiomC{{${s}$}}\UnaryInfC{{$B$}}")));
    let axioms = r"\AxiomC{$A$}".repeat(5);
    let broad = (0..5).fold(axioms, |s, _| format!(r"{s}\QuinaryInfC{{$A$}}").repeat(5));
    for tex in [chain(400), nested(3000), wide(5000), inside, tree(&broad[..broad.len().min(60_000)])] {
        for display in [true, false] {
            match Formula::parse(&tex, display) {
                Ok(f) => drop(f.layout(MathOptions::new(10.))),
                Err(Error::Unsupported(why)) => assert!(why.starts_with("TeX "), "{why}"),
                Err(e) => assert!(matches!(e, Error::Limit(_)), "{e}"),
            }
        }
    }
    let pieces = [
        r"\AxiomC{$A$}",
        r"\AxiomC{}",
        r"\Axiom$A\fCenter B$",
        r"\UnaryInfC{$B$}",
        r"\BinaryInfC{$C$}",
        r"\UnaryInf$A\fCenter B$",
        r"\RightLabel{r}",
        r"\LeftLabel{$l$}",
        r"\rootAtTop",
        r"\noLine",
        r"\fCenter",
        r"\begin{prooftree}",
        r"\end{prooftree}",
        r"\begin{matrix}",
        r"\tag{1}",
        r"\over",
        "{",
        "}",
        "$",
        "&",
        "^2",
        "x",
    ];
    for a in pieces {
        for b in pieces {
            for c in pieces {
                if let Ok(f) = Formula::inspect(&tree(&format!("{a}{b}{c}")), true) {
                    let _ = f.layout(MathOptions::new(10.));
                }
            }
        }
    }
}

#[cfg(feature = "publication")]
#[test]
fn braille_refuses_the_lines_of_a_proof() {
    use postext_engine::publication::braille::nemeth;
    // 1.x writes the conclusion and the premises as one product.
    let f = Formula::parse(&tree(r"\AxiomC{$A$}\UnaryInfC{$B$}"), true).unwrap();
    assert!(matches!(nemeth(&f), Err(Error::Unsupported(why)) if why.contains("proof tree")));
    let f = Formula::parse(&tree(r"\AxiomC{$A$}"), true).unwrap();
    assert_eq!(nemeth(&f).unwrap(), "⠠⠁");
}
