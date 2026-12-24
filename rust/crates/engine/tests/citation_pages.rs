#![cfg(feature = "csl")]
use postext_engine::{
    Chapter, Document, Edit, Engine, Inline, Snapshot,
    vdt::{GeneratedKind, Role},
};
use serde_json::{Value, json};
const BIB: &str = "\n\n:::references{format=bibtex}\n@book{a, author={Cole, Les}, title={A useful book}, year=2020, publisher={Example Press}}\n@book{b, author={García, Ana and Tan, Wei}, title={The second book}, year=2019, publisher={Publishing House}}\n:::\n";
fn engine() -> Engine {
    let mut e = Engine::new();
    for data in [
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..],
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf")[..],
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf")[..],
    ] {
        e.register_font("EB Garamond", data).unwrap();
    }
    e
}
fn document(source: &str, settings: Value) -> Document {
    Document::book(
        "Book",
        "en",
        vec![Chapter::new("source.md", "", source)],
        json!({"citations":settings,"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}}}),
    )
    .unwrap()
}
fn compose(raw: &str, cfg: Value) -> Snapshot {
    engine().compose(&document(&(raw.to_owned() + BIB), cfg)).unwrap()
}
fn text(v: &Snapshot) -> Vec<&str> {
    v.reading_order().filter_map(|i| i.text.map(|t| t.value.as_ref())).collect()
}
#[test]
fn an_expansion_after_a_surrogate_pair_maps_back_to_one_authored_range() {
    let raw = "𝄞 Before [@a], after.";
    let v = compose(raw, json!({}));
    let order = text(&v);
    assert_eq!(
        order,
        ["𝄞 Before (Cole, 2020), after.", "References", "Cole, L. (2020). A useful book. Example Press."]
    );
    let mut content = v.reading_order();
    let first = content.next().unwrap();
    let resolved = first.text.unwrap();
    let citation = resolved.spans.iter().find(|r| matches!(&r.role,Inline::Link(link) if &**link=="#ref-a")).unwrap();
    let src = resolved.original_range(citation.range.clone()).unwrap();
    assert_eq!(&raw[v.source_units(first.id, src).unwrap().bytes()], "[@a]");
    let rest = resolved.spans.last().unwrap();
    let src = resolved.original_range(rest.range.clone()).unwrap();
    assert_eq!(&raw[v.source_units(first.id, src).unwrap().bytes()], ", after.");
    let title = content.next().unwrap();
    let work = content.next().unwrap();
    assert_eq!(title.id, work.id);
    assert_eq!(v.anchor("ref-a"), Some(work.id));
    let g = work.first.generated.as_ref().unwrap();
    assert!(matches!(&g.kind,GeneratedKind::BibliographyEntry(id) if &**id=="a"));
    assert_ne!(title.first.generated.as_ref().unwrap().ordinal, g.ordinal);
    assert_eq!(v.line_source(work.first, &work.first.lines[0]).unwrap().bytes().len(), 0);
    assert!(!v.diagnostics().iter().any(|d| matches!(d.code, "specialized-source" | "unsupported-directive")));
}
#[test]
fn repeats_are_filtered_without_losing_their_original_keys() {
    let raw = "Read [@b].\n\n:::bibliography{scope=new title=\"First list\"}\n:::\n\nThen [@a; @b].\n\n:::bibliography{scope=new title=\"Second list\"}\n:::";
    let v = compose(raw, json!({"style":"ieee"}));
    let t = text(&v);
    assert_eq!(t.len(), 6);
    assert_eq!(t[0], "Read [1].");
    assert_eq!((t[1], t[4]), ("First list", "Second list"));
    assert!(t[2].starts_with("[1]\u{2002}A. García"));
    assert!(t[5].starts_with("[2]\u{2002}L. Cole"));
    let v = compose("Read [@b] and [@a; @unknown].", json!({"bibliography":{"auto":false}}));
    assert_eq!(text(&v).len(), 1);
    assert!(text(&v)[0].contains("@unknown"));
    assert!(v.diagnostics().iter().any(|d| d.code == "unknown-citation-key"));
}
#[test]
fn inline_and_authored_note_calls_share_the_same_counter() {
    let v = compose("Observe [^n] and [@a].\n\n[^n]: Read [@b].", json!({"style":"chicago-notes-bibliography"}));
    let page = v.page(0).unwrap();
    let notes = page.notes().collect::<Vec<_>>();
    assert_eq!(notes.len(), 2);
    assert_eq!(page.fragments[0].lines[0].text(), "Observe 1 and 2.");
    assert!(notes[0].lines[0].text().starts_with("1\u{2002}Read Ana García"));
    assert!(notes[1].lines[0].text().starts_with("2\u{2002}Les Cole"));
    assert!(
        v.reading_order().filter(|r| matches!(r.first.role, Role::Note(_))).all(|r| !r
            .text
            .unwrap()
            .value
            .contains("[@"))
    );
}
#[test]
fn editing_a_reference_invalidates_dependent_text_and_its_generated_list() {
    let engine = engine();
    let s = format!("Read [@a].\n\n:::pagebreak\n\nMore [@b].{BIB}");
    let mut session = engine.session(document(&s, json!({}))).unwrap();
    let v = session.compose().unwrap();
    let i = s.find("Cole").unwrap();
    let update = session.edit(Edit::new(&v, 0, i..i + 4, "Young")).unwrap();
    let after = &update.snapshot;
    assert!(text(&v)[0].contains("(Cole, 2020)"));
    assert!(text(after)[0].contains("(Young, 2020)"));
    assert!(after.pages().eq(engine.compose(after.document()).unwrap().pages()));
    assert!(update.damage.iter().any(|d| d.page == 0));
}

#[test]
#[cfg(feature = "publication")]
fn generated_links_and_backlinks_survive_logical_export() {
    let v = compose("One [@a], another [@a], then @b.", json!({"style":"chicago-notes-bibliography"}));
    let source = v.manuscript();
    assert!(std::ptr::eq(v.citations().unwrap(), source.citations().unwrap()));
    let html = String::from_utf8(v.export(postext_engine::Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert!(!html.contains("[@"));
    assert_eq!(html.matches("role=\"doc-noteref\"").count(), 3);
    assert_eq!(html.matches("role=\"doc-footnote\"").count(), 3);
    let mut ids = std::collections::BTreeSet::new();
    for suffix in html.split(" id=\"").skip(1) {
        let key = suffix.split('"').next().unwrap();
        assert!(ids.insert(key), "duplicate {key}");
    }
    for suffix in html.split(" href=\"#").skip(1) {
        let key = suffix.split('"').next().unwrap();
        assert!(ids.contains(key), "unresolved {key}");
    }
}
#[test]
fn generated_note_calls_are_renumbered_with_their_areas() {
    let e = engine();
    let d = document(
        &format!("First [@a].\n\n:::pagebreak\n\nSecond [@b].{BIB}"),
        json!({"style":"chicago-notes-bibliography"}),
    );
    let mut cfg = d.config().clone();
    cfg["footnotes"] = json!({"numbering":"page"});
    let v = e.compose(&d.with_config(cfg).unwrap()).unwrap();
    assert_eq!(v.page_count(), 2);
    for p in v.pages() {
        assert_eq!(p.notes().count(), 1);
        let note = p.notes().next().unwrap();
        let reading = &note.generated.as_ref().unwrap().text.value;
        assert!(reading.starts_with("1\u{2002}"), "{reading}");
        assert_eq!(reading.matches("1\u{2002}").count(), 1);
        assert!(reading.starts_with(note.lines[0].text()));
        assert!(p.fragments[0].lines[0].text().ends_with("1."));
    }
}

#[test]
#[cfg(feature = "publication")]
fn generated_and_authored_note_readings_use_their_own_resolved_prefix() {
    let source = format!("Observe [^n] and [@a].\n\n[^n]: Read [@b].{BIB}");
    let d = document(&source, json!({"style":"chicago-notes-bibliography"}));
    let mut cfg = d.config().clone();
    cfg["footnotes"] = json!({"noteNumberPosition":"inline","numberGap":"em","markerTemplate":"({n})"});
    let v = engine().compose(&d.with_config(cfg).unwrap()).unwrap();
    let mut readings = v
        .reading_order()
        .filter(|r| matches!(r.first.role, Role::Note(_)))
        .map(|r| r.text.unwrap().value.as_ref())
        .collect::<Vec<_>>();
    readings.sort();
    assert_eq!(readings.len(), 2);
    assert!(readings[0].starts_with("(1)\u{2003}Read Ana García"), "{readings:?}");
    assert!(readings[1].starts_with("(2)\u{2003}Les Cole"), "{readings:?}");
    let html = String::from_utf8(v.export(postext_engine::Format::HtmlReflowable).unwrap().bytes).unwrap();
    let asides =
        html.split("role=\"doc-footnote\"").skip(1).map(|s| s.split_once("</aside>").unwrap().0).collect::<Vec<_>>();
    assert_eq!(asides.len(), 2);
    for aside in asides {
        assert!(!aside.contains("<sup>"), "{aside}");
        assert_eq!(aside.matches('\u{2003}').count(), 1);
        assert_eq!(aside.matches("role=\"doc-backlink\"").count(), 1);
    }
}

#[test]
fn statement_and_bibliography_have_distinct_generated_ids_and_interchange_positions() {
    let raw = ":::callout{type=\"card\"}\n- See [@a].\n:::\n\n::bibliography";
    let doc = Document::book(
        "Book",
        "en",
        vec![Chapter::new("one.md", "", format!("{raw}{BIB}"))],
        json!({"citations": {}, "calloutStyles":[{"id":"card","numbering":{"label":"Lemma"}}]}),
    )
    .unwrap();
    let view = engine().compose(&doc).unwrap();
    let generated = view
        .reading_order()
        .filter_map(|r| r.first.generated.as_ref().map(|g| (g.ordinal, view.interchange_index(r.first), &g.kind)))
        .collect::<Vec<_>>();
    assert_eq!(generated.len(), 3);
    assert!(matches!(generated[0].2, GeneratedKind::Statement));
    assert!(matches!(generated[1].2, GeneratedKind::BibliographyHeading));
    assert!(matches!(generated[2].2, GeneratedKind::BibliographyEntry(_)));
    assert_eq!(generated[0].1, 1);
    assert!(generated.windows(2).all(|p| p[0].1 < p[1].1));
    assert_eq!(generated.iter().map(|p| p.0).collect::<std::collections::BTreeSet<_>>().len(), 3);
}
#[test]
fn ragged_entries_divide_words_only_with_permission() {
    let raw = "Read [@a; @b].";
    for (ragged, expected) in [(false, false), (true, true)] {
        let config = json!({"citations":{"bibliography":{"fontSize":{"value":14,"unit":"pt"}}},
            "page":{"sizePreset":"custom","width":{"value":64,"unit":"mm"},"height":{"value":200,"unit":"mm"},
              "margins":{"left":{"value":8,"unit":"mm"},"right":{"value":8,"unit":"mm"}}},
            "layout":{"layoutType":"single"},
            "bodyText":{"hyphenation":{"enabled":true,"ragged":ragged,"zone":{"value":0,"unit":"pt"}}}});
        let chapters =
            vec![Chapter::new("source.md", "", raw.to_owned() + &BIB.replace("useful", "comprehensive typographical"))];
        let v = engine().compose(&Document::book("Book", "en", chapters, config).unwrap()).unwrap();
        let entries = v.pages().flat_map(|p| p.lines()).filter(|(f, _)| f.generated.is_some());
        let lines: Vec<_> = entries.map(|(_, l)| l.text()).collect();
        assert_eq!(lines.iter().any(|t| t.ends_with('-')), expected, "{lines:?}");
    }
}

/// One entry with a long DOI and one with a name cut short, as CSL JSON.
fn references() -> String {
    let entries = json!([
        {"id":"far","type":"article-journal","title":"Mill","author":[{"family":"Ruiz","given":"A."}],"DOI":"10.1000/xyz.very-long/doi_part"},
        {"id":"many","type":"book","title":"Hands","author":[{"family":"Gil","given":"Ana"},{"family":"others"}]}]);
    format!("\n\n:::references{{format=csl-json}}\n{entries}\n:::\n")
}

fn lines(raw: &str, settings: Value) -> Vec<String> {
    let source = Document::markdown(raw.to_owned() + &references()).with_config(settings).unwrap();
    let view = engine().compose(&source).unwrap();
    view.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect()
}

#[test]
fn an_address_in_angle_brackets_breaks_as_a_word() {
    let mut divided = 0;
    for width in (90..150).step_by(4) {
        let cfg = json!({"citations":{"style":"oscola"},"layout":{"layoutType":"single"},
            "page":{"width":{"value":width,"unit":"mm"}}});
        let printed = lines("T [@far].\n\n:::bibliography\n:::", cfg);
        assert!(!printed.iter().any(|l| l.starts_with(['.', '_'])), "{width}: {printed:?}");
        divided += printed.iter().filter(|l| l.ends_with('/')).count();
    }
    assert!(divided > 0);
}

#[test]
fn a_family_named_others_stands_for_the_missing_names() {
    let printed = lines("Said [@many].", json!({"citations":{"style":"apa"}}));
    assert!(printed[0].contains("Gil et\u{a0}al."), "{printed:?}");
}

#[test]
fn note_numbers_restart_with_citations_at_each_chapter() {
    let printed = lines("# One\n\nA [@far].\n\n# Two\n\nB [@many].", json!({"citations":{"style":"oscola"}}));
    assert!(["A 1.", "B 1."].iter().all(|call| printed.iter().any(|l| l == call)), "{printed:?}");
}

#[test]
fn a_folded_citation_leaves_the_name_and_the_full_stop_to_its_sentence() {
    let cfg = json!({"style":"chicago-notes-bibliography","notes":"warichu","bibliography":{"auto":false}});
    let v = compose("As @a says. Then [@b].", cfg);
    let t = text(&v)[0];
    assert!(t.starts_with("As ColeLes Cole, "), "{t}");
    assert!(t.contains(" says. Then Ana García"), "{t}");
    assert!(t.ends_with(".."), "{t}");
}
