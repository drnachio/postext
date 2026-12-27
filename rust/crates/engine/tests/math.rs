use postext_engine::{Error, math::Formula};

#[test]
fn presentation_tree_is_native_and_retains_source() {
    let source = r"\frac{x^2}{\sqrt[3]{y}} < \alpha";
    let f = Formula::parse(source, true).unwrap();
    let fraction = &f.root().children()[0];
    assert_eq!(fraction.name(), "mfrac");
    assert_eq!(fraction.children()[0].name(), "msup");
    assert_eq!(fraction.children()[1].name(), "mroot");
    assert_eq!(fraction.children()[1].children()[1].text(), "3");
    assert_eq!(f.tex(), source);
    assert!(f.display());
    let xml = f.mathml();
    assert!(xml.contains(r#"<mo>&lt;</mo><mi>α</mi>"#));
    assert!(
        xml.contains(r#"<annotation encoding="application/x-tex">\frac{x^2}{\sqrt[3]{y}} &lt; \alpha</annotation>"#)
    );
    assert!(f.prefixed_mathml().contains("<mml:mfrac>"));
    assert!(f.unsupported().is_empty());
}

#[test]
fn expression_state_never_crosses_languages_or_calls() {
    let first = Formula::parse(r"k_e=3\label{eq:ke}\tag{1}", true).unwrap();
    let other = Formula::parse(r"k_e=4\label{eq:ke}\tag*{a}", true).unwrap();
    assert_eq!(first.labels(), ["(1)"]);
    assert_eq!(other.labels(), ["a"]);
    assert_eq!(first, Formula::parse(first.tex(), true).unwrap());
    assert_eq!(Formula::parse(r"x\tag{3}", false).unwrap().labels().len(), 0);
}

#[test]
fn unknown_commands_are_inert_and_explicit() {
    let source = r"\input{a} + \input{b} + \foo";
    assert!(matches!(Formula::parse(source, false), Err(Error::Unsupported(_))));
    let f = Formula::inspect(source, false).unwrap();
    assert_eq!(f.unknown_macros(), [r"\input", r"\foo"]);
    assert!(f.mathml().contains(r#"<mtext mathcolor="red">\input</mtext>"#));
    let g = Formula::parse(r"\boxed{x}+\cancel{y}", false).unwrap();
    assert_eq!(g.unsupported(), ["menclose"]);
    let escaped = Formula::parse("\\text{<span>\u{7} \\& \"a\"}", false).unwrap().mathml();
    assert!(!escaped.contains("<span>"));
    assert!(!escaped.contains('\u{7}'));
    assert!(escaped.contains("&lt;span&gt;"));
    #[cfg(feature = "publication")]
    roxmltree::Document::parse(&escaped).unwrap();
}

#[test]
fn malformed_or_excessive_input_fails_without_losing_parser_state() {
    for s in
        ["", "x^", "x^2^3", "x_1_2", r"\frac{1}", "{x", "}", r"\left(x", r"\begin{matrix}x\end{cases}", r"\sqrt[3{x}"]
    {
        assert!(Formula::parse(s, false).is_err(), "{s:?}");
    }
    for s in ["x".repeat(65537), "x+".repeat(10_000), format!("{}x{}", r"\sqrt{".repeat(200), "}".repeat(200))] {
        assert!(matches!(Formula::inspect(&s, true), Err(Error::Limit(_))));
    }
    assert!(Formula::parse("x", false).is_ok());
}

#[test]
fn valid_and_truncated_unicode_inputs_are_deterministic() {
    let mut x = 0x65ef_d903_u32;
    let tokens = [
        "{}",
        "{",
        "}",
        "é",
        "𝛂",
        "x",
        "0",
        r"\sqrt",
        r"\frac",
        r"\sin",
        r"\left",
        r"\right",
        r"\foo",
        "_",
        "^",
        r"\text{東京}",
        r"\alpha",
        "🖋",
        "+",
        ")",
        "(",
        r"\begin{matrix}",
        r"\end{matrix}",
        "&",
        "<",
        "$",
        r"\ce{H2O}",
        r"\,",
        "\\",
        "\n",
        "%",
    ];
    for n in 0..1800 {
        let mut input = String::new();
        for _ in 0..=n % 23 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            input.push_str(tokens[(x >> 16) as usize % tokens.len()]);
        }
        let Ok(formula) = Formula::inspect(&input, n % 2 == 0) else { continue };
        assert_eq!(Formula::inspect(&input, n % 2 == 0).unwrap(), formula);
        #[cfg(feature = "publication")]
        {
            let xml = formula.mathml();
            roxmltree::Document::parse(&xml).unwrap_or_else(|e| panic!("{e}: {input:?}"));
            let _ = postext_engine::publication::braille::nemeth(&formula);
        }
    }
}
