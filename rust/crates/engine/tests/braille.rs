#![cfg(feature = "publication")]

use postext_engine::{
    CancellationToken, Chapter, Document, Engine, Error, ExportOptions, Format, Stage,
    math::Formula,
    publication::braille::{self, Code, Grade, MathCode, Options, ascii, cell, unicode},
};
use serde_json::json;

#[test]
fn all_six_dot_patterns_roundtrip_and_embossers_reject_eight_dots() {
    let text: String = ('\u{2800}'..='\u{283f}').collect();
    assert_eq!(unicode(&ascii(&text)), text);
    assert_eq!(cell(""), Some('\u{2800}'));
    assert_eq!(cell("135"), Some('⠕'));
    assert_eq!(cell("18"), Some('⢁'));
    assert_eq!(cell("90"), None);
    let mut edition = Document::markdown("A").manuscript().unwrap().braille(&Default::default()).unwrap();
    edition.pages[0][0] = "⢁".into();
    assert!(matches!(edition.to_brf(), Err(Error::Export(_))));
    assert!(matches!(edition.to_pef(&Default::default()), Err(Error::Export(_))));
}

#[test]
fn french_literary_cells_keep_ligatures_and_the_scope_of_each_indicator() {
    // CBFU §§1.2, 1.7, 2.1, 2.5. BRF keeps the cells legible here.
    for (source, expected) in [
        ("cæcum Æ", "C>CUM .>"),
        ("ABC def", "..ABC DEF"),
        ("ÉTÉ!", "..=T=6"),
        ("L'EUROPE", "..L'EUROPE"),
        ("Un A II", ".UN .A ..II"),
        ("HCl ABCd", ".H.CL .A.B.CD"),
        ("UN DEUX TROIS QUATRE", "3.UN DEUX TROIS .QUATRE"),
        ("10-20 3.14", ",*#-<# ,%4*?"),
        ("18h30 4x4 31/12/2003", r",*\H%# ,?X? ,%*/*</<##%"),
        ("AB5XXw10Z", ".A.B,:.X.XW*#.Z"),
        ("88Haüy", r",\\;.HA\Y"),
        ("1â2", ",*;*,<"),
    ] {
        let v = braille::translate(source, Code::French, Grade::Uncontracted);
        assert_eq!(ascii(&v.cells), expected, "{source}");
        assert!(v.diagnostics.is_empty(), "{source} {:?}", v.diagnostics);
    }
}

#[test]
fn spanish_numbers_distinguish_every_lowercase_letter_with_a_digit_cell() {
    for (source, expected) in [
        ("234ae", r#"#BCD"A"E"#),
        ("234a5", r#"#BCD"AE"#),
        ("b1d4", r##"#"BA"DD"##),
        ("3b2c3", r#"#C"BB"CC"#),
        ("1a 2b", r#"#A"A #B"B"#),
        ("abc jjj", "ABC JJJ"),
        ("1k2", "#AK#B"),
        ("2A 2é 2á", "#B.A #B! #B("),
        ("1.234,56", "#A'BCD1EF"),
        ("(34ab)", r##"<#CD"A"B>"##),
    ] {
        let v = braille::translate(source, Code::Spanish, Grade::Uncontracted);
        assert_eq!(ascii(&v.cells), expected, "{source}");
        assert!(v.diagnostics.is_empty(), "{source} {:?}", v.diagnostics);
    }
    let parts = [braille::Piece::from("b1"), braille::Piece::from("d4")];
    let v = braille::translate_pieces(&parts, Code::Spanish, Grade::Uncontracted);
    assert_eq!(ascii(&v.cells), r##"#"BA"DD"##);
    let v = braille::translate("234ae", Code::Ueb, Grade::Uncontracted);
    assert_eq!(ascii(&v.cells), "#BCD;AE");
}

#[test]
fn code_and_grade_apply_to_words_and_whole_documents() {
    let text = |s: &str, code, grade| ascii(&braille::translate(s, code, grade).cells);
    assert_eq!(text("the and of for", Code::Ueb, Grade::Contracted), "! & ( =");
    assert_eq!(text("there", Code::Ueb, Grade::Contracted), "THERE");
    assert_eq!(text("the", Code::Ueb, Grade::Uncontracted), "THE");
    assert_ne!(text("123", Code::French, Grade::Uncontracted), text("123", Code::Spanish, Grade::Uncontracted));
    assert_eq!(text("cafe\u{301}", Code::French, Grade::Uncontracted), text("café", Code::French, Grade::Uncontracted));
    let settings = Options { grade: Some(Grade::Contracted), lines_per_page: Some(500), ..Default::default() };
    let (s, notes) = settings.resolve(&json!({"cellsPerLine":1,"grade":1}), "es-ES");
    assert_eq!(s.grade, Grade::Uncontracted);
    assert_eq!(s.code, Code::Spanish);
    assert_eq!(s.math_code, MathCode::Latex);
    assert_eq!((s.cells_per_line, s.lines_per_page), (10, 100));
    assert_eq!(notes[0].code, "braille.gradeUnavailable");
}

#[test]
fn structural_math_never_silently_drops_an_unhandled_symbol() {
    for (source, cells) in [
        ("x^2+1", "X^2\"+1"),
        (r"\frac{1}{2}", "?1/2#"),
        (r"\sqrt{x^2+y^2}", ">X^2\"+Y^2\"]"),
        (r"\alpha+\beta", ".A+.B"),
        (r"\int_0^1 x\,dx", "!;0^1\"XDX"),
        (r"\sum_{i=1}^{n} i", "\".,S%I .K #1<N]I"),
        (r"\sum\nolimits_{i} x", "\".,S%I]X"),
        (r"\int\limits_a^b t", "!;A^B\"T"),
        (r"\left\{x\middle|x>2\right\}", ".(X\\X .1 #2.)"),
        (r"\begin{pmatrix}a&b\\c&d\end{pmatrix}", ",(A B,) ,(C D,)"),
    ] {
        let f = Formula::parse(source, false).unwrap();
        assert_eq!(ascii(&braille::nemeth(&f).unwrap()), cells, "{source}");
    }
    let f = Formula::parse("x+🦀", false).unwrap();
    assert!(braille::nemeth(&f).is_err());
    let doc = Document::markdown(r"Check $\unknown{x}$ and $\unknown{x}$.");
    let manuscript = doc.manuscript().unwrap();
    let result = manuscript.export(Format::Brf).unwrap();
    assert_eq!(result.diagnostics.iter().filter(|d| d.code == "braille.mathFallback").count(), 1);
    assert!(String::from_utf8(result.bytes).unwrap().contains("UNKNOWN"));
}

#[test]
fn wrap_stays_inside_the_embosser_and_always_makes_progress() {
    for width in 0..=103 {
        for indent in [0, 1, 2, 8, usize::MAX] {
            let input = unicode(&"ABC".repeat(113));
            let rows = braille::wrap(&input, width, indent, indent, Code::Ueb);
            assert!(rows.iter().all(|l| l.chars().count() <= width.clamp(2, 100)));
            assert_eq!(ascii(&rows.concat()).replace([' ', '-'], ""), ascii(&input));
        }
    }
}

fn book() -> Document {
    Document::book(
        "Salt & Water <1>",
        "en",
        vec![
            Chapter::new("one.md", "", "# Start\n\nThe **first** $x^2+1$ paragraph.[^a]\n\n[^a]: A note."),
            Chapter::new("two.md", "", "# Next\n\n- One\n- Two\n\n| A | B |\n|---|---|\n| 1 | 2 |"),
        ],
        json!({"braille":{"cellsPerLine":17,"linesPerPage":6}}),
    )
    .unwrap()
}

#[test]
fn logical_publications_share_the_same_rows_with_or_without_a_print_layout() {
    let doc = book();
    let manuscript = doc.manuscript().unwrap();
    let mut options = ExportOptions::default();
    options.braille.duplex = true;
    options.metadata.identifier = "id&<>".into();
    options.metadata.date = "2026-03-01".into();
    let edition = manuscript.braille(&options).unwrap();
    assert!(edition.pages.len() >= 3);
    let brf = edition.to_brf().unwrap();
    let pef = edition.to_pef(&options).unwrap();
    assert!(brf.ends_with(b"\r\n\x0c"));
    assert_eq!(brf.iter().filter(|&&b| b == 12).count(), edition.pages.len());
    assert_eq!(brf.windows(2).filter(|p| *p == b"\r\n").count(), edition.pages.len() * 6);
    let xml = roxmltree::Document::parse(&pef).unwrap();
    let find = |name: &str| xml.descendants().find(|e| e.has_tag_name(name)).unwrap();
    assert_eq!(find("title").text(), Some("Salt & Water <1>"));
    assert_eq!(find("identifier").text(), Some("id&<>"));
    assert_eq!(find("date").text(), Some("2026-03-01"));
    assert_eq!(find("volume").attribute("duplex"), Some("true"));
    let rows: Vec<_> =
        xml.descendants().filter(|e| e.has_tag_name("row")).map(|e| e.text().unwrap_or_default()).collect();
    assert_eq!(rows.len(), edition.pages.len() * 6);
    assert!(rows.iter().all(|s| s.chars().count() <= 17));
    let mut engine = Engine::new();
    engine
        .register_font(
            "EB Garamond",
            include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
        )
        .unwrap();
    let view = engine.compose(&doc).unwrap();
    let cancel = CancellationToken::new();
    for (format, expected) in [(Format::Brf, brf), (Format::Pef, pef.into_bytes())] {
        assert_eq!(manuscript.export_with(format, &options, &cancel, |_| {}).unwrap().bytes, expected);
        assert_eq!(view.export_with(format, &options, &cancel, |_| {}).unwrap().bytes, expected);
    }
    assert!(matches!(manuscript.export(Format::Svg), Err(Error::Unsupported(_))));
}

#[test]
fn logical_export_reports_progress_and_enforces_job_limits() {
    let doc = book();
    let cancel = CancellationToken::new();
    let result = doc.manuscript_with(&cancel, |p| {
        if p.stage == Stage::Parse && p.completed == 1 {
            cancel.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    let manuscript = doc.manuscript().unwrap();
    let token = CancellationToken::new();
    let result = manuscript.export_with(Format::Brf, &ExportOptions::default(), &token, |p| {
        if p.stage == Stage::Export {
            token.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    let small = ExportOptions { max_bytes: 4, ..Default::default() };
    for format in [Format::Brf, Format::Pef] {
        let result = manuscript.export_with(format, &small, &CancellationToken::new(), |_| {});
        assert!(matches!(result, Err(Error::Limit(_))));
    }
    assert!(!manuscript.export(Format::Brf).unwrap().bytes.is_empty());
}

#[test]
fn nemeth_preserves_grouping_alphabets_and_structural_modifiers() {
    for (source, expected) in [
        (r"\binom{n}{k}", "(N%K)"),
        (r"\binom{5}{3}", "(5%3)"),
        (r"\left\langle u,v\right\rangle", "..(U, V..)"),
        (r"\begin{bmatrix}x_1&y_1\\ x_2&y_2\end{bmatrix}", "@,(X1 Y1@,) @,(X2 Y2@,)"),
        (r"\tilde{y}", "\"Y<@:]"),
        (r"\ddot{\theta}", "\".?<**]"),
        (r"\underline{\text{kg}}", "\"KG%:]"),
        (r"\mathsf{A}", ",.;,A"),
        (r"\mathit{x}", "X"), // Variables are italic in print (7.4.3).
        (r"\mathfrak{R}", "_,R"),
    ] {
        let f = Formula::parse(source, false).unwrap();
        assert_eq!(ascii(&braille::nemeth(&f).unwrap()), expected, "{source}");
    }
}
