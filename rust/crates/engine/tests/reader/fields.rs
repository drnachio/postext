use super::*;

fn price_proof() -> Snapshot {
    compose(
        &[
            "[Café](https://example.net/cafe) :tab *12,50*  \nPan\t[5,60](https://example.net/pan)\n\nNombre :tab{at=end leader=rule}\n\nPlain.",
        ],
        json!({"bodyText":{"fontFamily":"EB Garamond","tabStops":[{"position":"75%","align":"decimal","leader":"."}]}}),
    )
}

#[test]
fn the_fixed_layer_uses_shaped_field_origins_and_keeps_one_selectable_separator() {
    let v = price_proof();
    let files = archive(&v, Format::EpubFixed);
    graph(&files, v.page_count());
    let pages: Vec<_> = files.iter().filter(|(k, _)| k.contains("/pages/") && k.ends_with(".xhtml")).collect();
    assert_eq!(pages.len(), 1);
    let doc = xml(pages[0].1);
    // The page number is read too, after the text.
    let body = |n: &roxmltree::Node| !n.ancestors().any(|n| n.attribute("class") == Some("pt-running"));
    let rows: Vec<_> = doc.descendants().filter(|n| n.attribute("class") == Some("line")).filter(body).collect();
    let expected = ["Café\t12,50", "Pan\t5,60", "Nombre\t", "Plain."];
    assert_eq!(rows.len(), expected.len());
    for (row, want) in rows.iter().zip(expected) {
        let actual: String = row.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
        assert_eq!(actual, want);
        let cells: Vec<_> = row.descendants().filter(|n| n.attribute("class") == Some("pt-field")).collect();
        let count = if want.ends_with('\t') {
            2
        } else if want.contains('\t') {
            3
        } else {
            0
        };
        assert_eq!(cells.len(), count, "{want}");
        if count > 0 {
            let rule = cells[1].attribute("style").unwrap();
            assert!(rule.contains("position:absolute") && rule.contains("tab-size:0"));
        }
    }
    // In HTML each word has its place, and the tab stands between them.
    let html = String::from_utf8(v.export(Format::Html).unwrap().bytes).unwrap();
    assert_eq!(html.matches(" data-apart=\"\"").count(), expected.len() + 1);
    let html = super::words::joined(&html);
    assert!(html.contains("Café\t"));
    assert_eq!(html.matches("<a href=\"https://example.net/").count(), 2);
    assert!(html.contains("<em>12,50</em>"));
    assert!(!html.contains("<em>.</em>"));
}

#[test]
fn the_reading_edition_keeps_hard_rows_marks_and_one_hidden_guide_per_stop() {
    let v = price_proof();
    let files = archive(&v, Format::Epub);
    graph(&files, v.page_count());
    let pages: Vec<_> = files.iter().filter(|(k, _)| k.contains("/text/") && k.ends_with(".xhtml")).collect();
    assert_eq!(pages.len(), 1);
    let doc = xml(pages[0].1);
    let has = |p: roxmltree::Node<'_, '_>, name: &str| {
        p.attribute("class").is_some_and(|s| s.split_ascii_whitespace().any(|k| k == name))
    };
    let rows: Vec<_> = doc.descendants().filter(|&n| has(n, "pt-tab-row")).collect();
    assert_eq!(rows.len(), 3);
    for (row, want) in rows.iter().zip(["Café\t12,50", "Pan\t5,60", "Nombre\t"]) {
        let actual: String = row.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
        assert_eq!(actual, want);
        assert_eq!(row.descendants().filter(|&n| has(n, "pt-tab-part")).count(), 2);
        let leader = row.descendants().find(|&n| has(n, "pt-tab-fill")).unwrap();
        assert_eq!(leader.attribute("aria-hidden"), Some("true"));
        assert!(leader.text().is_none());
        assert!(has(leader, if want.starts_with("Nombre") { "pt-leader-rule" } else { "pt-leader-dots" }));
    }
    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert_eq!(html.matches("class=\"pt-tab-row").count(), 3);
    assert_eq!(html.matches("<a href=\"https://example.net/").count(), 2);
    assert!(html.contains("<em>12,50</em>"));
    let plain = compose(&["Plain\ttext."], json!({}));
    let html = String::from_utf8(plain.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert!(!html.contains("pt-tab-"));
}

#[test]
fn keep_a_single_semantic_separator_for_repeated_stops_and_non_bmp_text() {
    let v = compose(
        &["𝒜té\t\t15,00\n\n**Hôtel**\tété\t*24*"],
        json!({
        "bodyText":{"fontFamily":"EB Garamond","tabStops":[
            {"position":"35%","align":"start"},{"position":"84%","align":"end","leader":"."}]}}),
    );
    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    let body = html.split_once("<main>").unwrap().1;
    assert_eq!(body.matches("class=\"pt-tab-row").count(), 2);
    assert_eq!(body.matches("class=\"pt-tab-part").count(), 5);
    assert_eq!(body.matches('\t').count(), 3);
    assert!(body.contains("𝒜té") && body.contains("15,00") && body.contains("<em>24</em>"));
    assert_eq!(body.matches("pt-leader-dots").count(), 2);
    for f in [Format::Epub, Format::EpubFixed] {
        graph(&archive(&v, f), v.page_count());
    }
}

#[test]
fn a_wrapping_row_keeps_the_opening_page_marks_and_linked_note() {
    let text = format!(
        ":::paragraphs{{style=price}}\n[Riverside](https://example.net/) {}:tab [14,75](https://example.net/price)[^a]  \nAfternoon :tab 5,00\n:::\n\n[^a]: A special offer.",
        "ferry from the east bank of the river ".repeat(24)
    );
    let pt = |value| json!({"unit":"pt","value":value});
    let v = compose(
        &[&text],
        json!({
        "layout":{"layoutType":"single"},
        "page":{"width":pt(240),"height":pt(210),"margins":{"top":pt(20),"bottom":pt(20),"left":pt(20),"right":pt(20)}},
        "paragraphStyles":[{"id":"price","fontFamily":"EB Garamond","dropCap":{"lines":2},"tabStops":[
            {"position":"91%","align":"end","leader":"."}]}]}),
    );
    assert!(v.page_count() > 1);
    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    let body = html.split_once("<main>").unwrap().1;
    assert_eq!(body.matches("class=\"pt-tab-row").count(), 2);
    assert_eq!(body.matches("pt-leader-dots").count(), 2);
    assert_eq!(body.matches("pt-dropcap ").count(), 1);
    assert_eq!(body.matches("role=\"doc-noteref\"").count(), 1);
    assert_eq!(body.matches("role=\"doc-backlink\"").count(), 1);
    assert_eq!(body.matches("href=\"https://example.net/\"").count(), 1);
    assert_eq!(body.matches("href=\"https://example.net/price\"").count(), 1);
    for f in [Format::Epub, Format::EpubFixed] {
        graph(&archive(&v, f), v.page_count());
    }
}
