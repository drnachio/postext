//! Objects looking for a side column after the text of a section.
use postext_engine::{Document, Engine};
use serde_json::{Value, json};

fn beside(section: bool, count: usize) -> Value {
    let mm = |v: f64| json!({"unit":"mm","value":v});
    let pt = |v: f64| json!({"unit":"pt","value":v});
    let config = json!({
        "page":{"width":mm(100.),"height":mm(60.),"dpi":150,
           "margins":{"top":mm(10.),"bottom":mm(10.48),"left":mm(10.),"right":mm(10.)}},
        "layout":{"layoutType":"oneAndHalf","sideColumnPercent":20,"sideColumnRole":"floats","gutterWidth":mm(3.)},
        "bodyText":{"fontSize":pt(10.),"lineHeight":pt(14.),"textAlign":"left","firstLineIndent":pt(0.)},
        "calloutStyles":[{"id":"n","backgroundEnabled":false,"padding":{"top":pt(0.),"right":pt(0.),"bottom":pt(0.),"left":pt(0.)}}],
        "headings":{"levels":[{"level":2,"breakBefore":{"enabled":false}}]},
        "headingStyles":[{"id":"plain","layout":{"layoutType":"single"}}],
        "header":{"elements":[]},"footer":{"elements":[]}
    });
    let mut text = "Text.".to_owned();
    if section {
        text.push_str("\n\n## Section {style=\"plain\"}\n\nMore.");
    }
    for ch in ['A', 'B', 'C'].into_iter().take(count) {
        let lines = (1..=6).map(|i| format!("{ch}{i}")).collect::<Vec<_>>().join("\n\n");
        text.push_str(&format!("\n\n:::callout{{type=\"n\" span=\"side\"}}\n{lines}\n:::"));
    }
    let mut engine = Engine::new();
    for weight in [400, 700] {
        let path =
            format!("{}/../../../packages/postext-cli/fonts/EBGaramond-{weight}.ttf", env!("CARGO_MANIFEST_DIR"));
        engine.register_font("EB Garamond", std::fs::read(path).unwrap()).unwrap();
    }
    engine.compose(&Document::markdown(text).with_config(config).unwrap()).unwrap().document_tree()
}

fn kinds(d: &Value) -> Vec<&str> {
    d["contentWarnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w["kind"].as_str())
        .filter(|&k| matches!(k, "unplaced" | "afterText"))
        .collect()
}

#[test]
fn the_box_keeps_its_side_column_when_the_text_ends_after_a_change_of_section() {
    // Decision 373. The reference leaves B out after the single-column
    // heading. Give it a page, keeping the location of the warning.
    let d = beside(true, 2);
    assert_eq!(kinds(&d), ["afterText"]);
    assert_eq!(d["pages"].as_array().unwrap().len(), 2);
    let b = &d["pages"][1]["floats"][0];
    assert_eq!(b["columnIndex"], 1);
    let ids = b["callout"]["childIds"].as_array().unwrap();
    let blocks = d["pages"][1]["floats"].as_array().unwrap();
    let text = ids
        .iter()
        .map(|id| {
            let block = blocks.iter().find(|b| b["id"] == *id).unwrap();
            assert_eq!(block["pageIndex"], 1);
            block["lines"][0]["text"].as_str().unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(text, ["B1", "B2", "B3", "B4", "B5", "B6"]);
    let warning = d["contentWarnings"].as_array().unwrap().iter().find(|w| w["kind"] == "afterText").unwrap();
    assert_eq!(warning["pageIndex"], 1);
    assert_eq!(warning["sourceStart"], 103);
    assert_eq!(warning["sourceEnd"], 162);
    let several = beside(true, 3);
    assert_eq!(kinds(&several), ["afterText", "afterText"]);
    assert_eq!(several["pages"].as_array().unwrap().len(), 3);
}

#[test]
fn an_available_side_column_can_take_a_box_on_each_later_page() {
    let d = beside(false, 3);
    assert_eq!(kinds(&d), ["afterText", "afterText"]);
    assert_eq!(d["pages"].as_array().unwrap().len(), 3);
    let one = beside(true, 1);
    assert_eq!(one["pages"].as_array().unwrap().len(), 1);
    assert!(kinds(&one).is_empty());
}

#[path = "common/pages.rs"]
mod pages;

fn cited_box(lines: &str, declaration: bool) -> Document {
    let cfg = json!({
        "layout":{"layoutType":"oneAndHalf","sideColumnPercent":30,"sideColumnRole":"floats"},
        "calloutStyles":[{"id":"n","keepTogether":false}]
    });
    let picture = json!({
        "id":"a","kind":"bitmap","typeId":"figure","altText":"a","caption":"Picture a.",
        "bitmap":{"fileId":"a.png","format":"png","width":400,"height":300},
        "placement":{"position":"auto","span":"side"}
    });
    let mut text = format!("Before.\n\n:::callout{{type=\"n\" title=\"Note\"}}\n{lines}\n:::\n\nAfter.");
    if declaration {
        text.push_str("\n\n::resource{id=\"a\"}");
    }
    pages::document(&text, cfg, &[picture])
}

fn sheet(view: &postext_engine::Snapshot, word: &str) -> usize {
    let mut pages = view.pages().filter(|p| p.lines().any(|(_, l)| l.text().contains(word)));
    let found = pages.next().unwrap();
    assert!(pages.next().is_none(), "{word} repeated on another page");
    found.index
}

#[test]
fn the_side_picture_stays_with_its_reference_inside_a_divided_box() {
    let e = pages::engine();
    for (at, page) in [(0, 0), (6, 0), (11, 1), (16, 1), (24, 2)] {
        let lines = (0..26)
            .map(|i| if i == at { format!("See :ref{{id=\"a\"}} in row {i}.") } else { format!("Row {i}.") })
            .collect::<Vec<_>>()
            .join("\n\n");
        for declaration in [false, true] {
            let view = e.compose(&cited_box(&lines, declaration)).unwrap();
            assert_eq!(sheet(&view, "See"), page);
            assert_eq!(sheet(&view, "Picture"), page, "row {at}, declaration {declaration}");
        }
    }
}

#[test]
fn an_edit_moves_a_picture_to_the_rows_that_name_it_even_inside_one_paragraph() {
    use postext_engine::Edit;
    let e = pages::engine();
    let mut session = e.session(cited_box("See :ref{id=\"a\"}.", false)).unwrap();
    let first = session.compose().unwrap();
    assert_eq!(sheet(&first, "Picture"), 0);
    let at = first.document().chapter(0).unwrap().source.text().find("See").unwrap();
    let filler = "A page of text. ".repeat(120);
    let changed = session.edit(Edit::new(&first, 0, at..at, filler.as_str())).unwrap().snapshot;
    assert!(sheet(&changed, "Fig.") > 0);
    assert_eq!(sheet(&changed, "Fig."), sheet(&changed, "Picture"));
    let fresh = e.compose(changed.document()).unwrap();
    assert!(changed.pages().eq(fresh.pages()));
    assert_eq!(changed.diagnostics(), fresh.diagnostics());
    let last = session.edit(Edit::new(&changed, 0, at..at + filler.len(), "")).unwrap().snapshot;
    assert!(last.pages().eq(first.pages()));
    assert_eq!(last.diagnostics(), first.diagnostics());
}

/// A bottom reservation must account for the area a previous reference
/// already claimed for a note. Both objects fit in this column.
#[test]
fn the_footnote_stands_above_a_later_fixed_box() {
    let source = "A word.[^a]\n\n:::callout{type=\"f\" title=\"Fixed\"}\nInside the box.\n:::\n\nSome more.\n\n[^a]: The definition.";
    for layout in ["single", "double"] {
        for width in ["fill", "auto"] {
            let config = json!({
                "layout":{"layoutType":layout},
                "calloutStyles":[{"id":"f","placement":"fixed","width":width,
                    "fixed":{"anchor":{"to":"container","edge":"bottom-left"}}}]
            });
            let view = pages::view(source, config, &[]);
            let page = view.page(0).unwrap();
            let fixed = page.fragments.iter().find(|f| f.callout.is_some()).unwrap();
            let note = page.notes().next().unwrap();
            assert!(note.bounds.bottom() <= fixed.bounds.y, "{layout} {width} {:?} {:?}", note.bounds, fixed.bounds);
            // Auto is a title badge. Only a full-width box sets the body.
            assert_eq!(page.lines().any(|(_, l)| l.text() == "Inside the box."), width == "fill");
            assert!(page.positioned_lines().any(|(_, l)| l.text().contains("Fixed")));
            assert!(note.lines.iter().any(|l| l.text().contains("The definition.")));
        }
    }
}
