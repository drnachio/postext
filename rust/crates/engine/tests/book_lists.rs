//! The lists a book makes of itself, on composed pages.
#![cfg(feature = "publication")]
use postext_engine::{
    Chapter, Document, Edit, Engine, Format, Session, Snapshot,
    vdt::{GeneratedKind, Role},
};
use serde_json::{Value, json};

fn session(chapters: &[&str], mut config: Value) -> Session {
    let mut e = Engine::new();
    for data in [
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..],
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf")[..],
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf")[..],
    ] {
        e.register_font("EB Garamond", data).unwrap();
    }
    if config["layout"].is_null() {
        config["layout"] = json!({"layoutType":"single"});
    }
    let chapters = chapters.iter().enumerate().map(|(i, text)| Chapter::new(format!("{i}.md"), "", *text)).collect();
    e.session(Document::book("Book", "en", chapters, config).unwrap()).unwrap()
}

fn listed(v: &Snapshot) -> Vec<String> {
    v.pages()
        .flat_map(|p| p.fragments.iter())
        .filter_map(|f| f.generated.as_ref())
        .filter(|g| matches!(g.kind, GeneratedKind::Index(_) | GeneratedKind::Glossary(_)))
        .map(|g| g.text.value.to_string())
        .collect()
}

const TERMS: &str = "\n\n:::terms\npar:\n  short: PAR\n  long: active radiation\n  description: Light for plants.\nkern:\n  term: Kerning\n  description: Space between letters\n  seeAlso: par\nl:\n  symbol: λ\n  description: Wavelength\n  unit: nm\n:::\n";

#[test]
fn an_index_lists_the_pages_of_the_marks_of_every_chapter() {
    let v = session(
        &[
            "Pears:index{term=pears} and apples:index{term=apples sub=red}.\n\n:::pagebreak\n:::\n\nMore pears:index{term=pears}.",
            "A quince:index{term=quince see=pears}.\n\n:::index\n:::",
        ],
        json!({"index":{"mergeRanges":false}}),
    )
    .compose()
    .unwrap();
    assert_eq!(listed(&v), ["A\u{2028}apples\u{2028}red, 1", "P\u{2028}pears, 1, 2", "Q\u{2028}quince. See pears"]);
    assert!(v.anchor("index-mark-1-1").is_some());
    assert!(v.diagnostics().iter().all(|d| d.code != "unsupported-directive"));
}

#[test]
fn a_glossary_lists_the_entries_in_use_with_their_pages() {
    let text = "Use :gls{par} and :gls{kern} with :gls{l}.\n\n:::glossary\n:::\n\n:::glossary{list=symbols}\n:::";
    let mut s = session(&[&(text.to_owned() + TERMS)], json!({}));
    let v = s.compose().unwrap();
    let rows = [
        "Kerning\u{2002}Space between letters, 1. See also PAR",
        "PAR\u{2002}active radiation. Light for plants, 1.",
        "λ\u{2002}Wavelength, nm, 1",
    ];
    assert_eq!(listed(&v), rows);
    let owner = v.anchor("gls-par").unwrap();
    assert!(v.reading_order().any(|i| i.id == owner && i.first.anchor.as_deref() == Some("gls-par")));
    assert!(v.diagnostics().is_empty(), "{:?}", v.diagnostics());
    // A use that goes takes its entry with it.
    let at = text.find(" and :gls{kern}").unwrap();
    let update = s.edit(Edit::new(&v, 0, at..at + " and :gls{kern}".len(), "")).unwrap();
    assert_eq!(listed(&update.snapshot), rows[1..]);
}

#[test]
fn a_definition_stands_beside_its_line_or_goes_to_the_foot() {
    let text = format!("First words.\n\nHere :gls{{par}} is used.{TERMS}");
    let beside = |v: &Snapshot| {
        let p = v.page(0).unwrap().clone();
        let f = p.fragments.iter().find(|f| f.role == Role::Other("definition".into())).cloned();
        f.map(|f| (f, p))
    };
    let wide = json!({"page":{"width":{"value":20,"unit":"cm"},"height":{"value":20,"unit":"cm"},
        "margins":{"left":{"value":5,"unit":"cm"},"right":{"value":5,"unit":"cm"}}},"glossary":{"margin":{"enabled":true}}});
    let mut s = session(&[&text], wide);
    let v = s.compose().unwrap();
    let (note, page) = beside(&v).unwrap();
    assert!(note.lines[0].text().starts_with("PAR Light"));
    let line = page.fragments.iter().flat_map(|f| f.lines.iter()).find(|l| l.text().starts_with("Here")).unwrap();
    assert!((note.lines[0].baseline() - line.baseline()).abs() < 1e-6);
    assert!(note.bounds.x > page.content.x + page.content.width);
    let source = v.line_source(&note, &note.lines[0]).unwrap();
    assert_eq!(source.start.utf8, text.find(" :gls").unwrap() - 1);
    // It follows its line when the text above it grows.
    let grown = s.edit(Edit::new(&v, 0, 0..0, "One more paragraph.\n\n")).unwrap().snapshot;
    let (moved, _) = beside(&grown).unwrap();
    assert!(moved.bounds.y > note.bounds.y);

    let narrow = json!({"page":{"width":{"value":12,"unit":"cm"},"height":{"value":18,"unit":"cm"},
        "margins":{"left":{"value":1,"unit":"cm"},"right":{"value":1,"unit":"cm"}}},"glossary":{"margin":{"enabled":true}}});
    let v = session(&[&text], narrow.clone()).compose().unwrap();
    assert!(beside(&v).is_none());
    let page = v.page(0).unwrap();
    assert!(page.notes().any(|f| f.lines[0].text().contains("PAR Light for plants.")));
    assert_eq!(v.diagnostics().iter().map(|d| d.code).collect::<Vec<_>>(), ["glossaryMarginUnplaced"]);
    let mut dropped = narrow;
    dropped["glossary"]["margin"]["fallback"] = "none".into();
    let v = session(&[&text], dropped).compose().unwrap();
    assert_eq!(v.page(0).unwrap().notes().count(), 0);
}

#[test]
fn links_reach_their_own_row_and_ids_stay_unique() {
    let filler = "Plain words go on. ".repeat(130);
    let text = format!(
        "Pears:index{{term=pears}} :gls{{par}} :gls{{kern}} {filler} apples:index{{term=apples sub=red}} :gls{{par}} :gls{{kern}} end.\n\n:::index\n:::\n\n:::glossary\n:::{TERMS}"
    );
    let margins = json!({"page":{"width":{"value":20,"unit":"cm"},"height":{"value":20,"unit":"cm"},
        "margins":{"left":{"value":5,"unit":"cm"},"right":{"value":5,"unit":"cm"}}},
        "glossary":{"link":"all","margin":{"enabled":true,"use":"every"}}});
    // One paragraph on two pages has two definitions on each of them.
    let v = session(&[&text], margins).compose().unwrap();
    for format in [Format::Html, Format::HtmlReflowable] {
        let html = String::from_utf8(v.export(format).unwrap().bytes).unwrap();
        let values =
            |name: &str| html.split(name).skip(1).map(|s| s.split('"').next().unwrap().to_owned()).collect::<Vec<_>>();
        let mut ids = values(" id=\"");
        let links = values("href=\"#");
        assert!(links.iter().all(|l| ids.contains(l)), "{format:?}");
        let mut rows: Vec<_> = links.iter().filter(|l| l.trim_start_matches("pt-a-").starts_with("gls")).collect();
        rows.sort();
        rows.dedup();
        assert_eq!(rows.len(), 2, "{format:?}");
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count, "{format:?}");
    }
    #[cfg(feature = "pdf")]
    v.export(Format::Pdf).unwrap();
}

#[test]
fn a_term_can_have_any_number_of_levels() {
    let text = format!("Text:index{{term=\"{}\"}}.\n\n:::index\n:::", vec!["a"; 2_000].join("!"));
    let v = session(&[&text], json!({})).compose().unwrap();
    assert!(!listed(&v).is_empty());
}

#[test]
fn an_escaped_mark_prints_and_lists_nothing() {
    let v =
        session(&["Write \\:index{term=pears} here:index{term=plums}.\n\n:::index\n:::"], json!({})).compose().unwrap();
    assert_eq!(listed(&v), ["P\u{2028}plums, 1"]);
    assert!(v.page(0).unwrap().fragments[0].lines[0].text().contains(":index{term=pears} here."));
}

#[test]
fn a_use_that_ends_a_paragraph_keeps_its_source() {
    let text = format!("Here is :gls{{kern}}\n\nAfter.{TERMS}");
    let v = session(&[&text], json!({})).compose().unwrap();
    let page = v.page(0).unwrap();
    let f = &page.fragments[0];
    let source = v.line_source(f, &f.lines[0]).unwrap();
    assert_eq!((source.start.utf8, source.end.utf8), (0, "Here is :gls{kern}".len()));
}

#[test]
fn numbers_print_as_the_text_of_an_entry() {
    let text = "Of :gls{year}.\n\n:::glossary\n:::\n\n:::terms\nyear:\n  term: 1984\n  description: 451\n:::";
    let v = session(&[text], json!({})).compose().unwrap();
    assert!(v.page(0).unwrap().fragments[0].lines[0].text().contains("Of 1984."));
    assert_eq!(listed(&v), ["1984\u{2002}451, 1"]);
}

#[test]
fn a_first_use_counts_again_in_each_chapter() {
    let text = format!("# One\n\nA :gls{{par}} and :gls{{par}}.\n\n# Two\n\nB :gls{{par}}.{TERMS}");
    for (scope, last) in [("chapter", "B active radiation (PAR)."), ("book", "B PAR.")] {
        let v = session(&[&text], json!({"glossary":{"firstUse":{"scope":scope}}})).compose().unwrap();
        let lines: Vec<_> = v
            .pages()
            .flat_map(|p| p.fragments.iter())
            .flat_map(|f| f.lines.iter())
            .map(|l| l.text().to_string())
            .collect();
        assert!(lines.iter().any(|l| l == "A active radiation (PAR) and PAR."), "{lines:?}");
        assert!(lines.iter().any(|l| l == last), "{lines:?}");
    }
}

#[test]
fn a_long_word_of_a_row_divides_with_a_hyphen() {
    let text = format!("Text:index{{term={}}}.\n\n:::index\n:::", "w".repeat(120));
    let v = session(&[&text], json!({})).compose().unwrap();
    let row = v.page(0).unwrap().fragments.iter().find(|f| f.generated.is_some()).cloned().unwrap();
    assert!(row.lines.iter().any(|l| l.text().ends_with("w-")));
}

#[test]
fn a_populated_index_ends_the_run_of_page_wide_titles() {
    let pt = |n| json!({"value":n, "unit":"pt"});
    let config = json!({
        "page":{"dpi":72, "width":pt(360), "height":pt(480), "margins":{"top":pt(20),"bottom":pt(20),"left":pt(20),"right":pt(20)}},
        "layout":{"layoutType":"double"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(10),"lineHeight":pt(13)},
        "headings":{"fontFamily":"EB Garamond","snapToGrid":true,"levels":[{
            "level":1,"span":"page","breakBefore":{"enabled":true,"parity":"any"},
            "marginBottom":pt(7),"advancedDesign":{"enabled":true,"minHeight":pt(72),
                "slot":{"elements":[{"id":"title","kind":"text","text":"{headingTitle}"}]}}
        }]}
    });
    let y = |tail: &str| {
        let source = format!("Pears:index{{term=pears}}.\n\n# Index\n\n:::index{tail}");
        let v = session(&[&source], config.clone()).compose().unwrap();
        let p = v.page(1).unwrap();
        let row = p.fragments.iter().find(|f| f.role == Role::Other("index".into())).unwrap();
        row.bounds.y - p.content.y
    };
    // 72 points of design and 7 points of space, to the next 13-point grid line.
    assert_eq!(y(""), 91.);
    assert_eq!(y("\n\n# Appendix\n\nMore text."), 91.);
}
