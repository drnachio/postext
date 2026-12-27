//! Proof signs keep a single outline, visible label and literal TeX.
use postext_engine::math::{Formula, MathOptions};

#[test]
fn commands_are_identifiers_and_their_ink_is_a_single_outline() {
    for (command, sign) in [(r"\square", "◻"), (r"\Box", "◻"), (r"\blacksquare", "◼")] {
        for display in [false, true] {
            let f = Formula::parse(command, display).unwrap();
            assert!(f.unknown_macros().is_empty());
            assert!(f.mathml().contains(&format!("<mi>{sign}</mi>")));
            assert!(f.mathml().contains(&format!(">{command}</annotation>")));
            let area = f.layout(MathOptions { em: 10., line_height: Some(12.), measure: Some(342.) }).unwrap();
            assert_eq!(area.width, 7.7792);
            assert_eq!(area.view_box.width, 778.);
            assert_eq!(area.view_box.height, 689.);
            let mut paths = 0;
            area.paths(|_, p| {
                assert!(!p.is_empty());
                paths += 1
            });
            assert_eq!(paths, 1);
        }
    }
    assert!(Formula::parse(r"\squared", false).is_err());
    assert_eq!(Formula::inspect(r"\squared", false).unwrap().unknown_macros().len(), 1);
}

#[test]
fn tags_expose_visible_content_without_losing_source_or_reinterpreting_plain_text() {
    for (tex, label) in [
        (r"a+1\tag*{$\square$}", "◻"),
        (r"a+1\tag{$\blacksquare$}", "(◼)"),
        (r"a+1\tag*{A $\blacksquare$}", "A\u{a0}◼"),
        (r"a+1\tag*{$ \Box $}", "◻"),
        (r"a+1\tag*{A}", "A"),
        (r"a+1\tag*{A\$}", "A$"),
    ] {
        let f = Formula::parse(tex, true).unwrap();
        assert_eq!(f.tex(), tex);
        assert_eq!(f.labels(), [label]);
        assert!(f.mathml().contains(&format!(">{tex}</annotation>")));
    }
    // A sign of mathematics in the words of a tag is an error, as in 1.x.
    for tex in [r"a+1\tag*{\$\square\$}", r"a+1\tag*{A$}"] {
        assert!(Formula::parse(tex, true).is_err());
    }
}

#[test]
fn tag_depth_complements_the_rounded_total_height() {
    for (tag, count) in [(r"\tag*{$\square$}", 4), (r"\tag*{$\blacksquare$}", 4), (r"\tag{3}", 6)] {
        let tex = format!("a+1{tag}");
        let layout = Formula::parse(&tex, true)
            .unwrap()
            .layout(MathOptions { em: 24., line_height: Some(28.8), measure: Some(456.) })
            .unwrap();
        let mut paths = 0;
        layout.paths(|_, _| paths += 1);
        assert_eq!(paths, count);
        assert_eq!(layout.width, 456.);
        assert_eq!(layout.height(), 23.995296);
        assert_eq!(layout.height(), layout.view_box.height);
    }
}

#[cfg(feature = "publication")]
#[test]
fn nemeth_shape_boundaries_depend_on_the_adjacent_atoms() {
    use postext_engine::publication::braille::{ascii, nemeth};
    for (tex, expected) in [
        (r"\square", "$4"),
        (r"\blacksquare", "$_4"),
        (r"(\square)", "($4)"),
        (r"a+\blacksquare", "A+ $_4"),
        (r"\square=\blacksquare", "$4.K$_4"),
        (r"\square\blacksquare", "$4$_4"),
        (r"a,\square,b", "A, $4, B"),
        (r"a\square,b", "A $4 , B"),
        (r"a\square:2", "A $4 3#2"),
        (r"x^2\square x", "X^2 $4 X"),
        (r"\frac{\square}{a}", "?$4/A#"),
        (r"\sqrt{\blacksquare}", ">$_4]"),
        (r"a\square_1", "A $4;1"),
        (r"a+1\tag*{$\square$}", "A+1"),
    ] {
        let f = Formula::parse(tex, true).unwrap();
        assert_eq!(ascii(&nemeth(&f).unwrap()), expected, "{tex}");
    }
}
