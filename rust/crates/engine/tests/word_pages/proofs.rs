//! Inspect real Word markup, including the distinction between an
//! authored x and a generated x at the right side of the same line.
use super::{
    CancellationToken, Chapter, Document, Engine, ExportOptions, Format, Package, Value, figures::review, json,
};
use postext_engine::FontDescriptor;
use std::sync::Arc;

fn write(name: &str) -> (Document, Package) {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-proofs.json")).unwrap();
    let (doc, pkg, _) = print_case(&v[name], false);
    (doc, pkg)
}

fn print_case(sample: &Value, embed_fonts: bool) -> (Document, Package, Vec<postext_engine::Diagnostic>) {
    let mut base: Value = serde_json::from_str(include_str!("../../../../migration/openers/publication.json")).unwrap();
    let cfg = &mut base["config"];
    cfg.as_object_mut().unwrap().extend(sample["config"].as_object().unwrap().clone());
    let chapter = Chapter::new("body.md", "", sample["markdown"].as_str().unwrap());
    let doc = Document::book("Study", "en", vec![chapter], cfg.take()).unwrap();
    let mut engine = Engine::new();
    let bytes: Arc<[u8]> =
        include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice().into();
    for family in ["EB Garamond", "Open Sans", "serif", "monospace"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                let mut descriptor = FontDescriptor::new(family).style(weight, italic);
                // Only the actual OFL face can be included in this package.
                descriptor.redistributable = family == "EB Garamond" && weight == 400 && !italic;
                engine.register_font(descriptor, bytes.clone()).unwrap();
            }
        }
    }
    let opt = ExportOptions { embed_fonts, ..Default::default() };
    let file = engine
        .compose(&doc)
        .unwrap()
        .export_with(Format::DocxFacsimile, &opt, &CancellationToken::new(), |_| {})
        .unwrap();
    (doc, Package::new(&file.bytes), file.diagnostics)
}

#[test]
fn the_exported_tab_is_unowned_and_never_steals_the_authored_letter() {
    let (doc, pkg) = write("literal");
    let story = pkg.story();
    assert!(story.contains(r#"<w:tabs><w:tab w:val="right" w:pos="6980"/></w:tabs><w:suppressAutoHyphens/>"#));
    let tab = story.split_once("<w:tab/>").unwrap().0.rsplit_once("<w:r>").unwrap().1;
    assert!(!tab.contains("<w:spacing"));
    let map = pkg.map();
    let row = &map["fragments"][1];
    assert_eq!(row["text"], "Lemma\u{a0}1. Inside x\tx");
    assert_eq!(row["m"], json!([-1, 9, 32, 8, -1, 2]));
    let rev = review(pkg, &doc, &[("Inside x", "Inside k"), (">x</w:t>", ">z</w:t>")]);
    let original = doc.chapter(0).unwrap().source.text();
    assert_eq!(rev.document.chapter(0).unwrap().source.text(), original.replace("Inside x", "Inside k"));
    assert!(rev.changes.iter().any(|c| c.reason == Some("generated")));
}

#[test]
fn an_overfull_final_line_justifies_without_an_early_tab_or_extra_source_unit() {
    for (name, expected, ranges) in [
        ("narrow", "Lemma\u{a0}1.\nInside. x\n", json!([-1, 9, 32, 7, -1, 3])),
        ("wrapped", "Lemma\u{a0}1. In-\nside🦉 x\n", json!([-1, 9, 32, 2, -1, 2, 34, 6, -1, 3])),
    ] {
        let (doc, pkg) = write(name);
        let xml = pkg.story();
        assert!(!xml.contains("<w:tab/>"));
        assert!(xml.contains(r#"<w:jc w:val="both"/>"#));
        assert!(xml.contains(r#"<w:spacing w:val="-2"/>"#));
        let map = pkg.map();
        let row = &map["fragments"][1];
        assert_eq!(row["text"], expected);
        assert_eq!(row["m"], ranges);
        assert!(review(pkg, &doc, &[]).changes.is_empty());
    }
}

#[test]
fn detached_numbering_keeps_its_face_without_acquiring_an_owner() {
    let (doc, pkg) = write("list");
    let map = pkg.map();
    let label = &map["fragments"][1];
    assert_eq!(label["target"]["kind"], "generated");
    assert_eq!(label["formats"][0]["flags"], "b");
    assert_eq!(label["m"], json!([-1, 8]));
    assert!(pkg.story().contains(r#"<w:tab w:val="right" w:pos="7123"/>"#));
    assert!(review(pkg, &doc, &[]).changes.is_empty());
}

#[test]
fn a_link_survives_as_one_anchor_and_a_multiword_sign_stays_inline() {
    let (doc, pkg) = write("link");
    assert_eq!(pkg.story().matches("<w:hyperlink ").count(), 1);
    let anchor = pkg.story().split_once("<w:hyperlink ").unwrap().1.split_once("</w:hyperlink>").unwrap().0;
    assert!(anchor.contains("the") && anchor.contains("coast") && !anchor.contains("<w:tab/>"));
    assert!(review(pkg, &doc, &[]).changes.is_empty());
    let (doc, pkg) = write("phrase");
    assert!(!pkg.story().contains("<w:tab/>"));
    assert_eq!(pkg.map()["fragments"][1]["text"], "Lemma\u{a0}1. Inside. Done here");
    assert!(review(pkg, &doc, &[]).changes.is_empty());
}

#[test]
fn an_empty_advance_needs_its_own_alignment_and_no_extra_character() {
    for case in ["code", "table", "heading", "formula", "both", "nested", "emptyPlain", "formulaTag"] {
        let (doc, pkg) = write(case);
        let text = if case == "formulaTag" { "\u{a0}" } else { "x" };
        let map = pkg.map();
        let fragment = map["fragments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["text"] == text && f["target"]["kind"] == "generated")
            .unwrap();
        assert_eq!(fragment["m"], json!([-1, 1]), "{case}");
        let tag = format!(r#"w:name="_ptx_{}""#, fragment["id"].as_str().unwrap());
        let before = pkg.story().split_once(&tag).unwrap().0;
        let props = before.rsplit_once("<w:p>").unwrap().1;
        assert!(
            props.contains(r#"<w:ind w:left="0" w:right="40" w:firstLine="0"/><w:jc w:val="right"/>"#),
            "{case} {props}"
        );
        assert!(!props.contains("<w:tabs>"));
        assert!(review(pkg, &doc, &[]).changes.is_empty(), "{case}");
    }
}

#[test]
fn the_bidi_title_is_pinned_to_the_logical_start_of_its_measure() {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-fit.json")).unwrap();
    let (doc, pkg, _) = print_case(&v["rightToLeft"], false);
    let before = pkg.story().split_once(">Lemma").unwrap().0;
    let props = before.rsplit_once("<w:p>").unwrap().1;
    assert!(props.contains("<w:bidi/>"));
    assert!(props.contains(r#"<w:ind w:left="40" w:right="0" w:firstLine="0"/><w:jc w:val="left"/>"#));
    assert!(review(pkg, &doc, &[]).changes.is_empty());
}

fn bidi_page(name: &str) -> String {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-bidi.json")).unwrap();
    let (doc, pkg, _) = print_case(&v[name], false);
    let xml = pkg.story().to_owned();
    assert!(review(pkg, &doc, &[]).changes.is_empty(), "{name}");
    xml
}

#[test]
fn an_rtl_line_uses_its_own_measure_and_logical_start_indent() {
    // At 72 dpi the 380 pt frame loses 16.5 pt on its right, then
    // receives two points of room on each side for Word.
    for (name, width) in [("single", 367.5), ("large", 357.), ("flush", 384.), ("end", 357.)] {
        let xml = bidi_page(name);
        let width = (width * 12700.) as i64;
        assert!(xml.contains(&format!(r#"<wp:extent cx="{width}" "#)), "{name}");
    }
    let xml = bidi_page("pageBreak");
    assert_eq!(xml.matches(r#"<wp:extent cx="4533900" "#).count(), 2);
    // The title and inset body have their own measures.
    let xml = bidi_page("title");
    assert!(xml.contains(r#"<wp:extent cx="4457700" "#));
}

#[test]
fn bidi_first_line_and_hanging_indents_follow_right_edges_only_on_pinned_lines() {
    for (name, first, left, right, align) in [
        ("many", 540, 40, 40, "both"),
        ("hanging", -540, 580, 40, "both"),
        ("startWrap", 540, 40, 0, "left"),
        ("startHang", -540, 580, 0, "left"),
        ("endWrap", 0, 0, 40, "right"),
        ("endHang", 0, 0, 40, "right"),
        ("centredWrap", 540, 0, 0, "center"),
        ("centredHang", -540, 540, 0, "center"),
        ("hardBreak", 540, 40, 0, "left"),
    ] {
        let xml = bidi_page(name);
        let (attr, n) = if first < 0 { ("hanging", -first) } else { ("firstLine", first) };
        let props = format!(r#"<w:ind w:left="{left}" w:right="{right}" w:{attr}="{n}"/><w:jc w:val="{align}"/>"#);
        assert!(xml.contains(&props), "{name} {props}");
    }
    for name in ["continued", "columns"] {
        let xml = bidi_page(name);
        assert_eq!(xml.matches(r#"w:firstLine="540""#).count(), 1);
    }
}

#[test]
fn list_numbers_have_their_own_direction_and_right_edge() {
    let xml = bidi_page("list");
    let mark = xml.split_once("<w:txbxContent>").unwrap().1.split_once("</w:txbxContent>").unwrap().0;
    assert!(!mark.contains("<w:bidi/>"));
    assert!(mark.contains("<w:rtl/>"));
    assert!(mark.contains(">1.</w:t>"));
    assert!(xml.contains("<wp:posOffset>4900930</wp:posOffset>"));
    assert!(xml.contains(r#"<wp:extent cx="4707763" "#));

    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-bidi.json")).unwrap();
    let (_, pkg, _) = print_case(&v["list"], true);
    // The marker narrows from the 12.1 pt estimate to 7.81 pt.
    // Including the 2 pt start and end insets, it still ends at 402 pt.
    assert!(pkg.story().contains(r#"<wp:extent cx="149987" "#));
    assert!(pkg.story().contains("<wp:posOffset>4955413</wp:posOffset>"));
}

#[test]
fn a_hyphen_after_an_unmeasured_number_calls_for_a_print_check() {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-fit.json")).unwrap();
    for case in ["plain", "wrapped", "ascii", "break", "ordinary", "header", "narrow"] {
        for embed in [false, true] {
            let (doc, pkg, warnings) = print_case(&v[case], embed);
            let mut notices = warnings.iter().filter(|w| w.code == "unfitted-line-prefix");
            if !embed && matches!(case, "plain" | "wrapped" | "ascii" | "break") {
                let w = notices.next().unwrap_or_else(|| panic!("{case}: {warnings:?}"));
                assert_eq!(w.page, Some(0));
                assert_eq!(w.source.as_ref().unwrap().start.utf16, 32);
            }
            assert!(notices.next().is_none(), "{case} {embed}");
            assert!(review(pkg, &doc, &[]).changes.is_empty());
        }
    }
}

#[test]
fn fallback_tracking_stays_on_letters_when_a_line_has_explicit_spaces() {
    fn first_space(xml: &str) -> &str {
        let run = xml.split_once("> </w:t>").unwrap().0;
        run.rsplit_once("<w:r>").unwrap().1
    }
    for case in ["startHang", "endHang", "centredHang"] {
        let story = bidi_page(case);
        assert!(story.contains(r#"<w:spacing w:val="-2"/>"#), "{case}");
        assert!(!first_space(&story).contains("<w:spacing"), "{case}");
    }
    // The small allowance on justified blanks is independent of tracking.
    assert!(first_space(&bidi_page("many")).contains(r#"<w:spacing w:val="-2"/>"#));
}

#[test]
fn unmeasured_words_in_a_multiline_box_report_one_print_risk_per_document() {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-bidi.json")).unwrap();
    for case in ["many", "continued", "columns", "bullet", "leftHanging", "endHang", "single", "hardBreak"] {
        for embed in [false, true] {
            let (doc, pkg, warnings) = print_case(&v[case], embed);
            let mut notices = warnings.iter().filter(|w| w.code == "unfitted-body-lines");
            if !embed && !matches!(case, "single" | "hardBreak") {
                let w = notices.next().unwrap_or_else(|| panic!("{case}: {warnings:?}"));
                assert_eq!(w.page, Some(0), "{case}");
                let source = w.source.as_ref().unwrap();
                assert!(source.end.utf16 > source.start.utf16);
            }
            assert!(notices.next().is_none(), "{case} {embed}");
            assert!(review(pkg, &doc, &[]).changes.is_empty(), "{case} {embed}");
        }
    }
}

#[test]
fn one_unavailable_family_still_needs_a_print_check_with_other_faces_embedded() {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-bidi.json")).unwrap();
    let mut sample = v["many"].clone();
    sample["config"]["codeStyle"] = json!({"inline":{"fontFamily":"monospace"}});
    sample["markdown"] = json!(sample["markdown"].as_str().unwrap().replace("sun", "`sun`"));
    let (doc, pkg, warnings) = print_case(&sample, true);
    let story = pkg.story();
    assert!(story.contains("EB Garamond PTX"));
    assert!(story.contains("monospace"));
    assert_eq!(warnings.iter().filter(|w| w.code == "unfitted-body-lines").count(), 1);
    assert!(review(pkg, &doc, &[]).changes.is_empty());
}

#[test]
fn worked_answers_remain_editable_beside_generated_numbers() {
    let source = "# Practice\n\n:::exercise{type=\"open\" lines=2}\nWhy?\n\n:::solution\nA printed answer.\n\nA second reason.\n:::\n:::\n\nAfter.";
    for placement in ["after", "chapterEnd"] {
        let config = json!({"exercises":{"solutions":{"placement":placement}}});
        let doc = Document::book("Workbook", "en", vec![Chapter::new("one.md", "First", source)], config).unwrap();
        for format in [Format::DocxSemantic, Format::Docx] {
            let bytes = doc.manuscript().unwrap().export(format).unwrap().bytes;
            let file = Package::new(&bytes);
            for text in ["A printed answer.", "A second reason."] {
                let map = file.map();
                let fragment = map["fragments"].as_array().unwrap().iter().find(|f| f["text"] == text).unwrap();
                assert_eq!(fragment["target"], json!({"kind":"markdown","chapter":0}));
            }
            let rev = review(file, &doc, &[("printed answer", "better answer"), ("second reason", "new reason")]);
            let expected = source.replace("printed answer", "better answer").replace("second reason", "new reason");
            assert_eq!(
                rev.document.chapter(0).unwrap().source.text(),
                expected,
                "{format:?} {placement} {:?}",
                rev.changes
            );
        }
    }
}
