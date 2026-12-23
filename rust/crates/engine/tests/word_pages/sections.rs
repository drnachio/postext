//! Inspect real section properties and then reapply a review.
use super::{Chapter, Document, Format, Package, Value, figures::review, json};

fn config() -> Value {
    json!({
        "layout":{"layoutType":"double"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "headings":{"levels":[{"level":1,"span":"page","breakBefore":{"enabled":true,"parity":"odd"}}]}
    })
}

fn export(doc: &Document, format: Format) -> Package {
    let source = doc.manuscript().unwrap();
    Package::new(&source.export(format).unwrap().bytes)
}

fn sections(pkg: &Package) -> Vec<&str> {
    pkg.story().split("<w:sectPr>").skip(1).map(|p| p.split_once("</w:sectPr>").unwrap().0).collect()
}

#[test]
fn a_new_page_balances_the_previous_columns_and_keeps_its_own_running_heads() {
    let source = "# Dawn\n\nEarly.[^a]\n\n# Dusk\n\nLate.[^b]\n\n[^a]: One.\n[^b]: Two.";
    let mut cfg = config();
    cfg["header"]["elements"] = json!([{"id":"head","kind":"text","content":"{chapterTitle}"}]);
    cfg["page"] = json!({"pageNumbering":{"format":"lower-roman","startAt":5}});
    cfg["footnotes"] = json!({"numbering":"chapter"});
    let doc = Document::markdown(source).with_config(cfg).unwrap();
    let pkg = export(&doc, Format::Docx);
    let sect = sections(&pkg);
    assert_eq!(sect.len(), 6);
    for (i, s) in sect.iter().enumerate() {
        assert_eq!(s.contains(r#"<w:cols w:num="2""#), matches!(i, 1 | 4));
        assert_eq!(s.contains("w:titlePg"), i % 3 == 0);
        assert_eq!(s.contains("eachSect"), i % 3 == 0);
        assert_eq!(s.contains("w:type w:val=\"continuous\""), i % 3 != 0);
        assert_eq!(s.contains("oddPage"), i == 3);
        assert_eq!(s.contains("w:start=\"5\""), i == 0);
        assert!(s.contains("w:fmt=\"lowerRoman\""));
        assert!(s.contains(if i < 3 { "rIdHdr1" } else { "rIdHdr2" }));
    }
    assert!(pkg.xml("word/header1.xml").contains(">Dawn<"));
    assert!(pkg.xml("word/header2.xml").contains(">Dusk<"));
    assert!(!pkg.xml("word/settings.xml").contains("evenAndOddHeaders"));
    let rev = review(pkg, &doc, &[(">Dusk<", ">Moonrise<")]);
    assert_eq!(rev.document.chapter(0).unwrap().source.text(), source.replace("Dusk", "Moonrise"));
    let plain = export(&doc, Format::DocxSemantic);
    assert_eq!(sections(&plain).len(), 1);
    assert!(!plain.story().contains("w:pgNumType"));
}

#[test]
fn only_redundant_break_controls_disappear_and_the_source_keeps_every_directive() {
    let src = ":::pagebreak\n\n:::columnbreak\n\nFirst.\n\n:::pagebreak\n\nSecond.\n\n:::columnbreak\n\n:::pagebreak\n\n# Dusk\n\nLast.\n\n:::columnbreak";
    let doc = Document::markdown(src).with_config(config()).unwrap();
    for format in [Format::Docx, Format::DocxSemantic] {
        let pkg = export(&doc, format);
        let plain = format == Format::DocxSemantic;
        assert_eq!(pkg.story().matches("ptx:pagebreak").count(), if plain { 2 } else { 1 });
        assert_eq!(pkg.story().matches("ptx:columnbreak").count(), usize::from(plain));
        let rev = review(pkg, &doc, &[(">Last.<", ">End.<")]);
        assert_eq!(rev.document.chapter(0).unwrap().source.text(), src.replace("Last.", "End."));
    }
}

#[test]
fn a_nested_heading_cannot_split_its_box_and_a_trailing_table_does_not_balance() {
    for suffix in ["", "\n\n:::pagebreak"] {
        let src = format!("First.\n\n:::callout\n# Dusk\n\nLast.\n:::{suffix}");
        let doc = Document::markdown(src.as_str()).with_config(config()).unwrap();
        let pkg = export(&doc, Format::Docx);
        let story = pkg.story();
        assert_eq!(sections(&pkg).len(), 1);
        assert!(!story.contains("w:headerReference"));
        assert!(!story.contains("w:titlePg"));
        assert!(!story.contains("ptx:pagebreak"));
        assert!(story.ends_with("</w:sectPr></w:body></w:document>"));
        assert!(story.contains("</w:tbl></w:sdtContent></w:sdt><w:sectPr>"));
        let rev = review(pkg, &doc, &[(">Dusk<", ">Noon<")]);
        assert_eq!(rev.document.chapter(0).unwrap().source.text(), src.replace("Dusk", "Noon"));
    }
}

#[test]
fn the_number_series_carries_across_chapters_but_only_its_own_opening_restarts() {
    let first = ":::numbering{format=\"一\" startAt=\"١٢\"}\n\n# Dawn\n\nAfter.";
    let next = ":::numbering{startAt=0}\n\n# Noon\n\nLunch.";
    let last = ":::numbering{format=decimal startAt=1}\n\n# Dusk\n\nEvening.";
    let doc = Document::book(
        "Book",
        "ja",
        vec![Chapter::new("one.md", "", first), Chapter::new("two.md", "", next), Chapter::new("three.md", "", last)],
        config(),
    )
    .unwrap();
    let pkg = export(&doc, Format::Docx);
    let sect = sections(&pkg);
    assert_eq!(sect.len(), 9);
    for (i, s) in sect.iter().enumerate() {
        assert_eq!(s.contains("w:fmt=\"japaneseCounting\""), i < 6, "{i} {s}");
        assert_eq!(s.contains("w:fmt=\"decimal\""), i >= 6);
        assert_eq!(s.contains("w:start=\"12\""), i == 0);
        assert_eq!(s.contains("w:start=\"1\""), i == 6);
    }
    assert!(!pkg.story().contains(":::numbering"));
    let rev = review(pkg, &doc, &[(">After.<", ">Before.<")]);
    assert_eq!(rev.document.chapter(0).unwrap().source.text(), first.replace("After.", "Before."));
    assert_eq!(rev.document.chapter(1).unwrap().source.text(), next);
    assert_eq!(rev.document.chapter(2).unwrap().source.text(), last);
}

#[test]
fn the_hidden_heading_keeps_paragraph_properties_in_schema_order() {
    let source = "# Dawn {hidden=\"true\"}\n\nFirst.";
    let doc = Document::markdown(source).with_config(config()).unwrap();
    let pkg = export(&doc, Format::DocxSemantic);
    assert!(pkg.story().contains(r#"<w:keepNext/><w:pageBreakBefore w:val="0"/><w:spacing "#));
    assert!(pkg.story().contains("<w:vanish/>"));
    let rev = review(pkg, &doc, &[(">First.<", ">Next.<")]);
    assert_eq!(rev.document.chapter(0).unwrap().source.text(), source.replace("First.", "Next."));
}

#[test]
fn explicit_parity_and_first_sheet_suppression_are_independent() {
    let mut cfg = config();
    cfg["header"]["elements"] = json!([
        {"id":"side","kind":"text","content":"Odd","parity":"odd","hideOnFirstPage":true},
        {"id":"back","kind":"text","content":"Even","parity":"even"},
        {"id":"open","kind":"text","content":"Opening","pages":"opener"}
    ]);
    let doc = Document::markdown("# Dawn\n\nEarly.\n\n# Dusk\n\nLate.").with_config(cfg).unwrap();
    let pkg = export(&doc, Format::Docx);
    assert!(pkg.xml("word/settings.xml").contains("<w:evenAndOddHeaders/>"));
    let sect = sections(&pkg);
    assert!(sect.iter().all(|s| s.contains(r#"<w:headerReference w:type="even""#)));
    let headers: Vec<_> = pkg.0.keys().filter(|k| k.starts_with("word/header")).map(|k| pkg.xml(k)).collect();
    assert!(headers.iter().any(|h| h.contains(">Even<") && !h.contains(">Odd<")));
    assert!(headers.iter().any(|h| h.contains(">Opening<") && !h.contains(">Odd<")));
    assert!(headers.iter().any(|h| h.contains(">Opening<") && h.contains(">Odd<")));
}

#[test]
fn an_authored_style_can_open_a_page_and_change_measure_in_the_same_step() {
    let mut cfg = config();
    cfg["headings"]["levels"][0] = json!({"level":1,"span":"column","breakBefore":{"enabled":false}});
    cfg["headingStyles"] = json!([{"id":"voyage","span":"page","breakBefore":{"enabled":true,"parity":"even"}}]);
    let doc = Document::markdown("Intro.\n\n# Dusk {style=\"voyage\"}\n\nAfter.").with_config(cfg).unwrap();
    let pkg = export(&doc, Format::Docx);
    let sect = sections(&pkg);
    assert_eq!(sect.len(), 5);
    assert_eq!(sect.iter().map(|s| if s.contains("w:num=\"2\"") { 2 } else { 1 }).collect::<Vec<_>>(), [2, 1, 1, 2, 1]);
    assert!(sect[2].contains("nextPage"));
    assert!(!pkg.story().contains("<w:pageBreakBefore/>"));
}
