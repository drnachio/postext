//! Nemeth transcriptions against the examples and rules of The Nemeth
//! Braille Code, 2022 edition. No certified transcriber reviewed them.
#![cfg(feature = "publication")]
use postext_engine::{
    Document, Format,
    math::Formula,
    publication::braille::{self, ascii},
};

fn cells(tex: &str) -> Option<String> {
    braille::nemeth(&Formula::parse(tex, false).unwrap()).ok().map(|s| ascii(&s))
}
fn check(cases: &[(&str, &str)]) {
    for (tex, expected) in cases {
        assert_eq!(cells(tex).as_deref(), Some(*expected), "{tex}");
    }
}

#[test]
fn signs_that_the_speech_engine_loses_are_written() {
    check(&[
        (r"\prod_{i=1}^n i=n!", "\".,P%I .K #1<N]I .K N&"),
        (r"\ce{2H2 + O2 -> 2H2O}", "#2,H2+,O2 $333O #2,H2,O"),
        (r"\ce{CH3COOH(aq) -> H2O(l)}", ",C,H3,C,O,O,H(AQ) $333O ,H2,O(L)"),
        // Russian letters each have their indicator (6.1.3, 6.2.3).
        (r"F_{\text{тр}} = \mu N", ",F;@@T@@R .K .M,N"),
        (r"\text{Шл}", "@@,:@@L"),
        ("A_{\u{1c1}}", ",A;$L"),
        (r"\ddot{\theta}", "\".?<**]"),
        (r"\check{x}", "\"X<_%]"),
        (r"\widetilde{AB}", "\",A,B<@,:]"),
        (r"\overbrace{a+b}", "\"A+B<.(]"),
        (r"\overbrace{a+b+c}^{n}", "\"A+B+C<.(<<N]"),
        (r"\underbrace{a+b}_{n}", "\"A+B%.)%%N]"),
        (r"\overset{f}{\to}", "\"$33O<F]"),
        (r"\Rightarrow x", "$77O X"),
        (r"\Leftrightarrow x", "$[77O X"),
        (r"\rightleftharpoons x", "$33@O$,[33 X"),
        (r"x\propto y", "X _= Y"),
    ]);
}

#[test]
fn reactions_and_named_commands_are_written() {
    check(&[
        (r"\ce{SO4^2- + Ba^2+ -> BaSO4 v}", ",S,O4^2-\"+,BA^2+ $333O ,BA,S,O4 $%33O"),
        (r"\ce{^{227}_{90}Th+}", ";90^227\",TH^+"),
        (r"\ce{CuSO4.5H2O}", ",CU,S,O4*5,H2,O"),
        (r"\xrightarrow{f}", "\"$33O<F]"),
        (r"|x|+\|x\|", "\\X\\+\\\\X\\\\"),
        (r"{n\choose k}", "(N%K)"),
    ]);
    // Two lines without a bar have no notation outside a binomial.
    for tex in [r"{a\atop b}", r"{n\brack k}", r"\left(x+{a\atop b}\right)"] {
        assert_eq!(cells(tex), None, "{tex}");
    }
}

#[test]
fn text_keeps_its_numbers_and_periods() {
    check(&[
        // A period was read as the digit 4.
        (r"\text{0}\text{.5 in}", "#0.5 IN"),
        (r"d_{0}\text{.}", "D0_4"),
        (r"\text{(5.000) × (1,000)}", "(5.000)@*(1,000)"),
        (r"\text{= 3}{\text{.6 × 10}}^{\text{3}}\text{ s}", ".K #3.6@*10^3 ;S"),
        (r"3{,}14", "#3,14"),
        (r"{10}^{2{,}5}", "#10^2,5"),
        (r"(10{,}0,3{,}4)", "(10,0, 3,4)"),
        (r"f(1,2)", "F(1, 2)"),
    ]);
}

#[test]
fn units_are_abbreviations() {
    check(&[
        (r"9{,}80\,\text{g}", "#9,80 ;G"),
        (r"8{,}19\,\text{cm}-2{,}39\,\text{cm}+3\,\text{cm}", "#8,19 CM -#2,39 CM +3 CM"),
        (r"(3\,\text{yd})^2=9\,\text{yd}^2", "(3 YD)^2 .K #9 YD^2"),
        (r"1\,\text{kg}\cdot\text{m}^2\text{/}\text{s}^2", "#1 KG*;M^2\"_/;S^2"),
        (r"{10}^{17}{\text{m}}^{3})", "#10^17 ;M^3\")"),
        (r"\frac{60\,\text{min}}{\text{h}}", "?60 MIN/;H#"),
        (r"\frac{\text{L}}{\text{T}}", "?,L/,T#"),
        (r"80\,\cancel{\text{m}}", "#80 [;M]"),
        (r"\frac{1}{2}\text{ hr}", "?1/2# HR"),
        (r"20\text{°}\text{C}", "#20^.*\",C"),
        (r"(2{,}0\hat{i})\text{m}", "(2,0\"I<_<]) ;M"),
        (r"5\,\text{m}\hat{u}", "#5 ;M \"U<_<]"),
        (r"3\,\text{ft.}", "#3 FT4"),
        (r"2\,\mathrm{d}x", "#2DX"),
        (r"2\text{nd}", "#2ND"),
        (r"\text{rate}\times\text{time}", "RATE@*TIME"),
    ]);
}

#[test]
fn the_numeric_indicator_follows_a_space_or_a_sign_of_operation() {
    check(&[
        (r"(3,1415+x)", "(3, 1415+X)"),
        (r"(-3{,}5)^{2}", "(-3,5)^2"),
        (r"(x=1,2)", "(X .K #1, #2)"),
        (r"\{1,2\}", ".(1, 2.)"),
        (r"\begin{pmatrix}1&-2\\0&1\end{pmatrix}", ",(#1 -#2,) ,(#0 #1,)"),
        (r"\frac{\sin^2 x}{\cos 2x}", "?SIN^2 X/COS #2X#"),
        (r"x5", "X\"5"),
        (r"x_1 5", "X1\"5"),
        (r"3\ast4", "#3@##4"),
        (r"3\cdot-2", "#3*\"-2"),
        (r"2\frac{1}{2}", "#2_?1/2_#"),
        (r"\log_{10}2", "LOG10 #2"),
        (r"\text{sen}\,0\text{°}=0", "SEN #0^.* .K #0"),
        (r"x=?", "X .K ="),
    ]);
}

#[test]
fn every_closing_sign_is_at_the_level_of_its_opening_sign() {
    check(&[
        (r"\frac{1}{V_a}=2", "?1/,V;A\"# .K #2"),
        (r"\sqrt{x_i}", ">X;I\"]"),
        (r"(D_{AD})", "(,D;,A,D\")"),
        (r"(60^\circ)", "(60^.*\")"),
        (r"\max_{\pi_{\theta}} x", "\"MAX%.P;.?\"] X"),
        (r"(y_w\mid x)", "(Y;W\"\\X)"),
        // A space before a comparison returns to the baseline.
        (r"\{F_x=1, F_y=2\}", ".(,F;X .K #1, ,F;Y .K #2.)"),
        (r"x_w^{(i)}+1", "X;W^(I)\"+1"),
        (r"x_{i,j}+1", "X;I[J\"+1"),
        (r"x_{i_1}", "X;I;;1"),
        (r"e^{x=y}", "E^X ^.K Y"),
        (r"A_{\hat{x}+\hat{y}}", ",A;\"X<_<]+;\"Y<_<]"),
        (r"x_{\text{max value}}", "X;MAX ;VALUE"),
        (r"x_a'", "X';A"),
        (r"|x||y|", "\\X\\\"\\Y\\"),
        (r"\frac{x^{\frac{1}{2}}}{2}", "?X^?1/2#\"/2#"),
    ]);
}

#[test]
fn rows_letters_and_bars() {
    check(&[
        (r"\left\{\begin{matrix}x\\y\end{matrix}\right.", ".,(X .,(Y"),
        (r"\{\begin{array}{l}x=1\\y=2\end{array}.", ".,(X .K #1 .,(Y .K #2_4"),
        (r"\begin{vmatrix}a&b\\c&d\end{vmatrix}", ",\\A B,\\ ,\\C D,\\"),
        (r"\mathit{abc}", ".ABC"),
        (r"\mathit{y}", "Y"), // 7.4.3
        (r"\mathbb{R}", ",_;,R"),
        (r"\overline{x}", "X:"),
        (r"\overline{x+y}", "\"X+Y<:]"),
        (r"0.\overline{12}", "#0.\"12<:]"),
    ]);
}

#[test]
fn a_typeform_reaches_numerals_and_nested_letters() {
    check(&[
        (r"A=\mathbf{0}", ",A .K _#0"),
        (r"\mathbf{345}", "_#345"),
        (r"\mathbf{x_1}", "_;X_#1"),
        (r"\mathbf{\frac{a}{b}}", "?_;A/_;B#"),
        (r"\mathbf{\vec{a}}", "\"_;A<$O]"),
        // The font has no lowercase Greek letters. TeX keeps them as they are.
        (r"\mathbf{\alpha\Gamma}", ".A_.,G"),
        (r"\mathbf{\sin x}", "SIN _;X"),
        (r"\mathbf{A\mathrm{1}}", "_;,A\"1"),
    ]);
}

#[test]
fn common_signs_of_the_code_are_written() {
    check(&[
        (r"\exists x\in A", "@=X @E ,A"),
        (r"A\cap B=\emptyset", ",A.%,B .K _0"),
        (r"p\land q\lor r", "P@%Q@+R"),
        (r"a\mp b", "A-+B"),
        (r"a\oplus b", "A$C_$+]B"),
        (r"a\ll b", "A \"K@\"K] B"),
        (r"\lfloor x\rfloor+\lceil y\rceil", "@;(X@;)+@^(Y@^)"),
        (r"\aleph_0", ",,A0"),
        // Parallel and perpendicular are signs of comparison (21.13).
        (r"a\parallel b", "A $L B"),
        (r"F_\perp x", ",F;$P\"X"),
        (r"a:b::c:d", "A \"1 B ;2 C \"1 D"),
        // 18.4.1. A closing bar still touches the name.
        (r"\ln|x|", "LN \\X\\"),
        (r"|\sin|", "\\SIN\\"),
        (r"\begin{pmatrix}a&\vdots\\b&\ddots\end{pmatrix}", ",(A %'',) ,(B ;'',)"),
        // An empty script prints nothing.
        (r"x_{}+1", "X+1"),
    ]);
}

#[test]
fn text_keeps_its_punctuation_and_small_digits() {
    check(&[
        (r"\text{Why? Yes!}", ",WHY8 ,YES6"),
        (r"n!", "N&"),
        (r"\text{“4.9”}", "8#4.9_0"),
        (r#"\text{the "end"}"#, "THE 8END0"),
        (r"5\,\text{cm²}+3", "#5 CM^2 +3"),
        (r"\text{10⁻³ m}", "#10^-3 ;M"),
        (r"\text{SO₄²⁻}", ",S,O;4^2-"),
        (r"\text{H₂O}", ",H2,O"),
        (r"\text{2½}", "#2_?1/2_#"),
        (r"5\,\text{µm}", "#5 .MM"),
        (r"\text{5 €}", "#5 @E"),
        (r"\text{§5}", "@,S#5"),
        (r"\text{x—y}", "X--Y"),
    ]);
}

/// The time grows with the length, also for signs left open.
#[test]
fn a_long_formula_is_quick() {
    let time = std::time::Instant::now();
    for tex in ["(".repeat(16_000), "|".repeat(16_000), format!(r"\mathbf{{{}}}", "a".repeat(16_000))] {
        assert!(cells(&tex).is_some());
    }
    assert!(time.elapsed().as_secs() < 5, "{:?}", time.elapsed());
}

#[test]
fn unlisted_notation_keeps_the_whole_formula_with_a_warning() {
    // The code has no breve, no monospaced type and no such letters.
    for tex in [r"\breve{y}", r"a+\mathtt{abc}", r"x\text{日}", r"x\text{ß}", r"\text{ı}+1", r"\text{ї}"] {
        assert_eq!(cells(tex), None, "{tex}");
        for format in [Format::Brf, Format::Pef] {
            let doc = Document::markdown(format!("See ${tex}$."));
            let result = doc.manuscript().unwrap().export(format).unwrap();
            assert_eq!(result.diagnostics.iter().filter(|d| d.code == "braille.mathFallback").count(), 1, "{tex}");
        }
    }
    let brf = |tex: &str| {
        let doc = Document::markdown(format!("${tex}$"));
        String::from_utf8(doc.manuscript().unwrap().export(Format::Brf).unwrap().bytes).unwrap()
    };
    assert!(brf(r"a+\breve{y}").contains("BREVE"));
    assert!(brf(r"\prod_i x").contains("\".,P%I]X"));
}

#[test]
fn only_cells_come_out() {
    let marks = [r"\hat", r"\text", r"\mathfrak", r"\mathbf", r"\sqrt", r"x_", r"\ce"];
    for c in ('\u{a1}'..='\u{52f}').chain('\u{2010}'..='\u{22ff}').chain('\u{1d400}'..='\u{1d420}') {
        for mark in marks {
            let Ok(f) = Formula::parse(&format!("{mark}{{{c}}}+1"), false) else { continue };
            if let Ok(s) = braille::nemeth(&f) {
                assert!(s.chars().all(|c| ('\u{2800}'..='\u{283f}').contains(&c)), "{mark} {c}");
                assert!(!ascii(&s).starts_with('+') || !c.is_alphabetic(), "{mark} {c} was lost");
            }
        }
    }
}
