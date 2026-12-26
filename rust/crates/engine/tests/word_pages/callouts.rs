//! Inspect the package before asking the native reader to reapply it.
use super::{Document, Format, PNG, Package, compose, figures::review, json, project_text};
use std::collections::BTreeSet;

const FLOW: [Format; 2] = [Format::Docx, Format::DocxSemantic];
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn write(doc: &Document, format: Format) -> Package {
    let source = doc.manuscript().unwrap();
    let out = source.export(format).unwrap();
    assert!(!out.diagnostics.iter().any(|d| d.code == "docxSource"), "{:?}", out.diagnostics);
    assert_eq!(out.bytes, source.export(format).unwrap().bytes);
    Package::new(&out.bytes)
}

#[test]
fn separate_label_title_and_body_edits_retain_the_opening_syntax() {
    let src = "---\ntitle: 🦉\n---\n\nCafé.\n\n:::callout{type=\"card\" title=\"Old\" label=\"Plan A\" title＝「The 🦉 sea」}\nInside **bright** prose.\n:::\n\nAfter.";
    let doc = Document::markdown(src)
        .with_config(json!({
            "calloutStyles":[{"id":"card","label":{"position":"top-left","background":{"hex":"#1b6aa0"}}}]
        }))
        .unwrap();
    for format in FLOW {
        let pkg = write(&doc, format);
        let story = pkg.story();
        assert!(story.contains("ptx:box:card"));
        assert!(!story.contains(":::callout"));
        assert_eq!(story.contains("w:cantSplit"), format == Format::Docx);
        assert_eq!(story.contains(r#"w:fill="1B6AA0""#), format == Format::Docx);
        let map = pkg.map();
        let fs = map["fragments"].as_array().unwrap();
        for (role, text) in [("attr:callout:title", "The 🦉 sea"), ("attr:callout:label", "Plan A")] {
            let f = fs.iter().find(|f| f["role"] == role).unwrap();
            let start = src[..src.find(text).unwrap()].encode_utf16().count();
            let len = text.encode_utf16().count();
            assert_eq!(f["range"], json!([start, start + len]));
            assert_eq!(f["m"], json!([start, len]));
            assert_eq!(f["text"], text);
        }
        let idle = review(write(&doc, format), &doc, &[]);
        assert!(idle.changes.is_empty());
        let rev = review(pkg, &doc, &[(">Plan A<", ">Plan B<"), (">The 🦉 sea<", "><"), (">bright<", ">gold<")]);
        assert_eq!(
            rev.document.chapter(0).unwrap().source.text(),
            src.replace("Plan A", "Plan B").replace("The 🦉 sea", "").replace("bright", "gold")
        );
        assert!(rev.diagnostics.is_empty(), "{:?}", rev.diagnostics);
    }
}

#[test]
fn nested_boxes_cannot_break_the_section_and_keep_their_own_list_style() {
    let src = "1. One.\n2. Two.\n\n:::callout{type=\"A & B\" span=\"page\"}\n1. Three.\n2. Four.\n\n:::callout{type=\"ab\" span=\"column\" title=\"Inlet\"}\n- Inside.\n  - Another.\n:::\n:::\n\n1. Five.";
    let doc=Document::markdown(src).with_config(json!({
        "layout":{"layoutType":"double"},
        "calloutStyles":[{"id":"a-b","name":"A & B","title":"Generated"},{"id":"ab","extends":"a-b","lists":{"bulletChar":"→"},"body":{"fontFamily":"Box Face","textAlign":"left"}}]
    })).unwrap();
    for format in FLOW {
        let pkg = write(&doc, format);
        let doc_xml = roxmltree::Document::parse(pkg.story()).unwrap();
        let ids = |key| {
            doc_xml
                .descendants()
                .filter(|n| n.has_tag_name(key))
                .map(|n| n.attribute((W, "val")).unwrap())
                .collect::<Vec<_>>()
        };
        let lists = ids("numId");
        assert_eq!(lists, ["1", "1", "2", "2", "3", "3", "4"]);
        let styles = pkg.xml("word/styles.xml");
        for name in ["PostextBoxab", "PostextBoxab2", "PostextListBoxab2", "PostextBoxTitleab2"] {
            assert!(styles.contains(&format!("w:styleId=\"{name}\"")), "{name}");
        }
        assert_eq!(styles.contains("Box Face"), format == Format::Docx);
        let numbering = pkg.xml("word/numbering.xml");
        assert_eq!(numbering.matches("w:val=\"→\"").count(), if format == Format::Docx { 9 } else { 0 });
        let tables = doc_xml.descendants().filter(|n| n.has_tag_name("tbl")).collect::<Vec<_>>();
        assert_eq!(tables.len(), 2);
        let grid = |i: usize| {
            tables[i]
                .descendants()
                .find(|e| e.has_tag_name("gridCol"))
                .unwrap()
                .attribute((W, "w"))
                .unwrap()
                .parse::<i64>()
                .unwrap()
        };
        assert!(grid(1) < grid(0));
        assert!(!tables[0].descendants().any(|node| node.has_tag_name("sectPr")));
        assert!(pkg.story().contains("ptx:box:A &amp; B"));
        let rev = review(pkg, &doc, &[(">Generated<", ">Override<"), (">Inside.<", ">Harbour.<")]);
        assert_eq!(rev.document.chapter(0).unwrap().source.text(), src.replace("Inside.", "Harbour."));
    }
}

#[test]
fn a_box_and_an_inline_figure_share_one_control_sequence() {
    let src = ":::callout{title=\"Forecast\"}\nTomorrow.\n\n:::figure{resource=\"a\"}\n::caption[The **river** bends.]\n:::\n:::\n\nAfter.";
    let doc = project_text(Some(PNG), false, src);
    let view = compose(&doc);
    for format in FLOW {
        let pkg = Package::new(&view.export(format).unwrap().bytes);
        let story = roxmltree::Document::parse(pkg.story()).unwrap();
        let tags = story
            .descendants()
            .filter(|n| n.has_tag_name("tag"))
            .map(|n| n.attribute((W, "val")).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(tags, ["ptx:box:", "ptx:figure:a"]);
        let ids = story
            .descendants()
            .filter(|n| n.has_tag_name("id"))
            .map(|n| n.attribute((W, "val")))
            .collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), 2);
        assert_eq!(pkg.pictures(), 1);
        let rev = review(pkg, &doc, &[(">Tomorrow.<", ">Tonight.<"), (">river<", ">ocean<"), (">After.<", ">End.<")]);
        assert_eq!(
            rev.document.chapter(0).unwrap().source.text(),
            src.replace("Tomorrow", "Tonight").replace("river", "ocean").replace("After", "End")
        );
    }
}

#[test]
fn long_rows_can_split_and_unknown_styles_stay_editable() {
    let src = format!(
        ":::callout{{type=\"short\"}}\nTiny.\n:::\n\n:::callout{{type=\"short\"}}\n{}\n:::\n\n:::callout{{type=\"absent\" title=\"Later\"}}\n:::",
        "A long sentence. ".repeat(600)
    );
    let doc =
        Document::markdown(src).with_config(json!({"calloutStyles":[{"id":"short","keepTogether":true}]})).unwrap();
    let out = doc.manuscript().unwrap().export(Format::Docx).unwrap();
    assert_eq!(out.diagnostics.iter().filter(|d| d.code == "unknownBoxStyle").count(), 1);
    let pkg = Package::new(&out.bytes);
    assert_eq!(pkg.story().matches("<w:cantSplit/>").count(), 2);
    assert_eq!(pkg.story().matches("<w:tblCellMar>").count(), 2);
    let rev = review(pkg, &doc, &[(">Later<", ">Return<")]);
    assert!(rev.document.chapter(0).unwrap().source.text().contains("title=\"Return\""));
}

#[test]
fn a_literal_fence_inside_a_listing_is_not_a_box() {
    let src = "~~~\n:::callout{title=\"Literal\"}\nInside.\n:::\n~~~";
    let doc = Document::markdown(src);
    for format in FLOW {
        let pkg = write(&doc, format);
        assert!(!pkg.story().contains("ptx:box"));
        assert!(pkg.story().contains(":::callout"));
        assert!(review(pkg, &doc, &[]).changes.is_empty());
    }
}

#[test]
fn an_unclosed_box_has_no_generated_word_control_or_phantom_end() {
    let source = "Before.\n\n:::callout{title=\"Keep the fence\"}\nInside.";
    let doc = Document::markdown(source);
    for mode in FLOW {
        let out = doc.manuscript().unwrap().export(mode).unwrap();
        let package = Package::new(&out.bytes);
        assert!(package.story().contains(":::callout"));
        assert!(!package.story().contains("ptx:box:"));
        assert_eq!(out.diagnostics.iter().filter(|d| d.code == "docxSource").count(), 1);
        assert_eq!(review(package, &doc, &[]).document.chapter(0).unwrap().source.text(), source);
    }
}

#[test]
fn a_box_keeps_its_inline_ink_without_changing_later_paragraphs() {
    let src = ":::callout\nInside **ink**.\n\n- A **list**.\n:::\n\nOutside **ink**.";
    let doc = Document::markdown(src)
        .with_config(json!({
            "calloutStyles":[{"id":"accent","body":{"boldColor":{"hex":"#e6ab15"}}}]
        }))
        .unwrap();
    let pkg = write(&doc, Format::Docx);
    let (frame, after) = pkg.story().split_once("</w:sdt>").unwrap();
    assert_eq!(frame.matches(r#"w:color w:val="E6AB15""#).count(), 2);
    assert!(!after.contains("E6AB15"));
    assert!(!write(&doc, Format::DocxSemantic).story().contains("E6AB15"));
}

#[test]
fn words_in_bold_and_italic_take_the_ink_of_the_bold() {
    let doc = Document::markdown("Both ***here***, *there*.")
        .with_config(json!({"bodyText":{"boldColor":{"hex":"#e6ab15"},"italicColor":{"hex":"#385978"}}}))
        .unwrap();
    let pkg = write(&doc, Format::Docx);
    assert_eq!(pkg.story().matches(r#"w:color w:val="E6AB15""#).count(), 1);
    assert_eq!(pkg.story().matches(r#"w:color w:val="385978""#).count(), 1);
}

#[test]
fn a_fixed_box_can_only_return_the_original_title() {
    let source = "Marée.\n\n:::callout{type=\"card\" label=\"Plan A\" title=\"Straße coast\"}\nInside.\n:::\n\nAfter.";
    let doc = Document::markdown(source)
        .with_config(json!({
            "layout":{"layoutType":"single"},
            "calloutStyles":[{"id":"card",
                "label":{"fontFamily":"Lora","position":"top-right","offset":{"value":6,"unit":"pt"}},
                "titleStyle":{"fontFamily":"Lora","textTransform":"uppercase"}}]
        }))
        .unwrap();
    let v = compose(&doc);
    let output = v.export(Format::DocxFacsimile).unwrap();
    let pkg = Package::new(&output.bytes);
    let map = pkg.map();
    let fields = map["fragments"].as_array().unwrap();
    let title = fields.iter().find(|f| f["role"] == "callout").unwrap();
    let start = source[..source.find("Straße").unwrap()].encode_utf16().count();
    assert_eq!(title["range"], json!([start, start + 12]));
    assert_eq!(title["m"], json!([start, 12]));
    assert_eq!(title["text"], "STRAßE COAST");
    assert_eq!(fields.iter().filter(|f| f["role"] == "callout").count(), 1);
    assert!(!fields.iter().any(|f| f["text"] == "Plan A"));
    assert!(review(Package::new(&output.bytes), &doc, &[]).changes.is_empty());
    let changed = review(pkg, &doc, &[("STRAßE", "STRAxE"), ("Plan A", "Plan B"), ("Inside.", "Within.")]);
    assert_eq!(
        changed.document.chapter(0).unwrap().source.text(),
        source.replace("Straße", "Straxe").replace("Inside.", "Within.")
    );
}
