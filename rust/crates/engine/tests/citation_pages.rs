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
fn the_next_chapter_inherits_only_new_document_note_calls() {
    let source = format!("Look [@a; @b]. Once more [@a]. Author [^n]. Unknown [@absent].\n\n[^n]: Read [@b].{BIB}");
    let layout = |style, notes, mode| {
        let config = json!({"citations":{"style":style,"notes":notes},"footnotes":{"numbering":mode}});
        let doc = Document::book("Book", "en", vec![Chapter::new("source.md", "", source.as_str())], config).unwrap();
        engine().compose(&doc).unwrap().document_tree()
    };
    let chicago = "chicago-notes-bibliography";
    assert_eq!(layout(chicago, "footnote", "document")["citationFootnotes"], 2);
    for tree in [
        layout(chicago, "footnote", "chapter"),
        layout(chicago, "warichu", "document"),
        layout("ieee", "footnote", "document"),
    ] {
        assert!(tree.get("citationFootnotes").is_none());
    }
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

fn endnotes(before: usize, paragraphs: usize, calls: &str, direction: &str) -> Document {
    let filler = "The river rises in the hills and runs for many miles through a dry valley before it meets the sea.";
    let words = filler.split_whitespace().cycle().take(before).collect::<Vec<_>>().join(" ");
    let lead = format!("{words}\n\n").repeat(paragraphs);
    let source = format!("{lead}Then the end.[^n] See {calls}.\n\n[^n]: A small note.{BIB}");
    let config = json!({
        "page":{"sizePreset":"custom","width":{"value":120,"unit":"mm"},"height":{"value":110,"unit":"mm"},"dpi":150},
        "direction":direction,
        "layout":{"layoutType":"oneAndHalf"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"},"lineHeight":{"value":13,"unit":"pt"}},
        "footnotes":{"placement":"chapterEnd"},
        "citations":{"style":"chicago-notes-bibliography","bibliography":{"auto":false}}
    });
    Document::book("Book", "en", vec![Chapter::new("source.md", "", source)], config).unwrap()
}

#[test]
fn generated_endnotes_reflow_without_reusing_the_callers_measurement() {
    let doc = endnotes(30, 1, "[@a; @b]", "ltr");
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let first = session.compose().unwrap();
    let check = |v: &Snapshot| {
        let mut lines = Vec::new();
        for p in v.pages() {
            for f in p.notes() {
                let col = p.columns[f.column].bounds;
                for line in f.lines.iter() {
                    assert!(line.bounds.right() <= col.right() + 1., "{:?} {:?}", line.bounds, col);
                    lines.push(line.text());
                }
            }
        }
        let text = lines.join(" ");
        for phrase in ["A small note.", "Cole", "García", "2020", "2019"] {
            assert_eq!(text.matches(phrase).count(), 1, "{text}");
        }
    };
    check(&first);
    let insert = "A longer opening paragraph with words to fill a column. ".repeat(9);
    let next = session.edit(Edit::new(&first, 0, 0..0, &insert)).unwrap().snapshot;
    check(&next);
    assert_eq!(next.document_tree(), e.compose(next.document()).unwrap().document_tree());
    let back = session.edit(Edit::new(&next, 0, 0..insert.len(), "")).unwrap().snapshot;
    assert_eq!(first.document_tree(), back.document_tree());
}

#[test]
fn a_citation_continues_in_the_wider_column_before_other_calls_from_the_same_paragraph() {
    let e = engine();
    for direction in ["ltr", "rtl"] {
        let doc = endnotes(78, 2, "[@a; @b], [@a] and [@b]", direction);
        let view = e.compose(&doc).unwrap();
        let pieces =
            view.pages().flat_map(|p| p.notes().map(move |f| (f, p.columns[f.column].bounds))).collect::<Vec<_>>();
        assert_eq!(pieces.len(), 5);
        let (start, narrow) = pieces[1];
        let (end, wide) = pieces[2];
        assert!(narrow.width < wide.width);
        assert_eq!(start.block, end.block);
        assert_eq!(start.role, end.role);
        assert_eq!(end.first_line, start.lines.len());
        assert!(start.lines[0].text().starts_with("2\u{2002}Les Cole"));
        assert!(end.lines.last().unwrap().text().ends_with("2019)."));
        assert!(pieces[3].0.lines[0].text().starts_with("3\u{2002}Cole"));
        assert!(pieces[4].0.lines[0].text().starts_with("4\u{2002}García"));
        for (f, col) in pieces {
            for line in f.lines.iter() {
                assert!(line.bounds.x >= col.x - 1. && line.bounds.right() <= col.right() + 1., "{line:?} {col:?}");
            }
        }
    }
}

#[test]
fn a_hidden_part_cannot_consume_the_first_citation_or_a_note_number() {
    let e = engine();
    for (enabled, attr) in [(false, ""), (true, " page=off"), (true, " page=NO"), (true, " page=0")] {
        let authored = |inside: &str| {
            let raw = format!(
                "Before.[^one]\n\n:::part{{number=II title=\"River\"{attr}}}\n{inside}\n:::\n\n\
                 After [@a]. See [source](https://a.org). End.[^end]\n\n\
                 [^one]: First note.\n\n[^hide]: Hidden note.\n\n[^end]: Last note.{BIB}"
            );
            let cfg = json!({
                "parts":{"page":enabled}, "layout":{"layoutType":"single"},
                "links":{"print":"notes","repeat":"first"},
                "footnotes":{"placement":"chapterEnd","numbering":"document"},
                "citations":{"style":"chicago-notes-bibliography"}
            });
            Document::book("Book", "en", vec![Chapter::new("source.md", "", raw)], cfg).unwrap()
        };
        let hidden = "See [@a, p. 3] and [@b]. [hidden](https://a.org).[^hide]\n\n:::bibliography";
        let doc = authored(hidden);
        let parsed = doc.parse(0).unwrap();
        let raw = postext_engine::citations::csl::Context::from_chapters([&parsed]).unwrap();
        assert_eq!(raw.occurrences().len(), 3);
        let view = e.compose(&doc).unwrap();
        assert_eq!(printed(&view), printed(&e.compose(&authored("")).unwrap()));
        let lines = printed(&view).concat().join(" ");
        assert!(lines.contains("After 2. See source3. End.4"), "{lines}");
        assert!(lines.contains("2\u{2002}Les Cole") && !lines.contains("García"), "{lines}");
        let occurrences = view.citations().unwrap().context().occurrences();
        assert_eq!(occurrences.len(), 1);
        assert_eq!(occurrences[0].block, raw.occurrences()[2].block);
        assert_eq!(occurrences[0].span, raw.occurrences()[2].span);
    }
}

#[test]
fn hiding_the_only_call_to_a_note_removes_its_citation_from_the_bibliography() {
    let source = format!(":::part{{page=false}}\nFirst.[^hide]\n:::\n\nVisible. [@a].\n\n[^hide]: Read [@b].{BIB}");
    let v = engine().compose(&document(&source, json!({}))).unwrap();
    let lines = printed(&v).concat().join(" ");
    assert!(lines.contains("Cole") && !lines.contains("García"), "{lines}");
}

#[test]
fn editing_part_visibility_restores_the_original_first_mention_and_its_source() {
    let raw = format!(":::part{{page=false title=\"Before\"}}\nInside [@a].\n:::\n\nOutside [@a].{BIB}");
    let at = raw.find("false").unwrap();
    let doc = document(&raw, json!({"style":"chicago-notes-bibliography", "bibliography":{"auto":false}}));
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let start = session.compose().unwrap();
    let opened = session.edit(Edit::new(&start, 0, at..at + 5, "true")).unwrap().snapshot;
    assert_eq!(opened.citations().unwrap().context().occurrences().len(), 2);
    assert_eq!(opened.document_tree(), e.compose(opened.document()).unwrap().document_tree());
    let back = session.edit(Edit::new(&opened, 0, at..at + 4, "false")).unwrap().snapshot;
    assert_eq!(back.citations().unwrap().context().occurrences().len(), 1);
    assert_eq!(start.document_tree(), back.document_tree());
    assert!(printed(&back).concat().join(" ").contains("Les Cole"));
}

#[test]
fn a_visible_note_can_still_use_a_definition_inside_a_suppressed_part() {
    let raw = format!(":::part{{page=false}}\n\n[^n]: Read [@a].\n\n:::\n\nOutside.[^n]{BIB}");
    let v = engine().compose(&document(&raw, json!({"bibliography":{"auto":false}}))).unwrap();
    let lines = printed(&v).concat().join(" ");
    assert!(lines.contains("Outside.1") && lines.contains("Read (Cole, 2020)"), "{lines}");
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

/// The lines of each page of a book, as 1.x prints them.
fn printed(v: &Snapshot) -> Vec<Vec<String>> {
    let lines = |p: &postext_engine::vdt::Page| p.lines().map(|(_, l)| l.text().to_owned()).collect();
    v.pages().map(lines).collect()
}
fn chapters(texts: &[&str]) -> Document {
    let chapters = texts.iter().enumerate().map(|(i, t)| Chapter::new(format!("{i}.md"), "", *t)).collect();
    Document::book("Book", "en", chapters, json!({"citations":{},"layout":{"layoutType":"single"}})).unwrap()
}
const COLE: &str = "Cole, L. (2020). A useful book. Example Press.";

#[test]
fn headings_and_brackets_side_by_side_keep_the_signs_of_1x() {
    let raw = "# Salt [see *this* @a]\n\nOne [@b].\n\n## As @b says\n\nMore [@a][@b], *so* [@a] [@b] and @a[@b].";
    let lines = printed(&compose(raw, json!({"bibliography":{"auto":false}}))).concat().join(" ");
    assert_eq!(
        lines,
        "Salt [see this @a] One (García & Tan, 2019). As @b says More [Cole (2020)][García & Tan (2019)], so (Cole, 2020) \
         (García & Tan, 2019) and Cole (2020)(García & Tan, 2019)."
    );
}

#[test]
fn a_name_in_the_words_of_a_link_does_not_cite() {
    let v = compose("See [the page of @a](https://example.org) and @a.", json!({"bibliography":{"auto":false}}));
    assert_eq!(printed(&v).concat(), ["See the page of @a and Cole (2020)."]);
}

#[test]
fn a_table_cell_reads_the_emphasis_around_a_citation() {
    let table = json!({"id":"tab","typeId":"table","kind":"table","caption":"By [see *this* @b]",
        "table":{"model":{"rows":[[{"content":"A [see *this* @a]"},{"content":"[@a, *own* words]"}]]}}});
    let manifest = json!({"version":2,"id":"book","name":"Book","locale":"en","configVersion":postext_engine::CONFIG_VERSION,
        "chapters":[{"title":"One","file":"0.md"}],"config":{"citations":{},"layout":{"layoutType":"single"}},"resources":[table]});
    let chapter = Chapter::new("0.md", "One", format!("One [@a].\n\n::resource{{id=\"tab\"}}{BIB}"));
    let doc = postext_engine::OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    let v = engine().compose(&doc).unwrap();
    let all = printed(&v).concat();
    for words in ["A [see this @a]", "[@a, own words]"] {
        let line = v.pages().flat_map(|p| p.lines()).map(|(_, l)| l).find(|l| l.text() == words);
        let line = line.unwrap_or_else(|| panic!("{words}: {all:?}"));
        assert!(line.line.runs.iter().any(|r| r.italic), "{words}");
    }
    assert!(all.iter().any(|l| l.contains("By (see this García & Tan, 2019)")), "{all:?}");
}

#[test]
fn a_last_chapter_without_text_has_the_list_on_its_page() {
    let first = format!("One [@a].{BIB}");
    let page = |lines: &[&str]| lines.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    for last in ["", "---\ntitle: End\n---\n"] {
        let v = engine().compose(&chapters(&[&first, last])).unwrap();
        assert_eq!(printed(&v), [page(&["One (Cole, 2020)."]), page(&["References", COLE])], "{last:?}");
    }
    let v = engine().compose(&chapters(&[&first, "", ""])).unwrap();
    assert_eq!(printed(&v), [page(&["One (Cole, 2020)."]), page(&[]), page(&["References", COLE])]);
    // With nothing to list there is nothing to put there.
    let v = engine().compose(&chapters(&["One.", ""])).unwrap();
    assert!(printed(&v).concat() == ["One."], "{:?}", printed(&v));
}

#[test]
fn the_list_of_an_empty_last_chapter_follows_the_edits() {
    let first = format!("One [@a].{BIB}");
    let engine = engine();
    let mut session = engine.session(chapters(&[&first, ""])).unwrap();
    let mut v = session.compose().unwrap();
    let edits = [(0, 4..8, "two"), (0, 4..7, "[@b]"), (1, 0..0, "End.\n"), (1, 0..5, "")];
    for (chapter, range, words) in edits {
        let update = session.edit(Edit::new(&v, chapter, range, words)).unwrap();
        v = update.snapshot;
        let fresh = engine.compose(v.document()).unwrap();
        assert_eq!(printed(&v), printed(&fresh), "{words:?}");
        assert!(v.pages().eq(fresh.pages()), "{words:?}");
    }
    assert_eq!(printed(&v).last().unwrap()[0], "References");
}

#[test]
fn a_citation_with_emphasis_inside_emphasis_still_cites() {
    let raw = "A *long italic with [see *also* @a] and @b [p. 3, *his* words] in it*, **bold [@a, *own* words]**.";
    let v = compose(raw, json!({"bibliography":{"auto":false}}));
    assert_eq!(
        printed(&v).concat().join(" "),
        "A long italic with (see also Cole, 2020) and García & Tan (2019, p.\u{a0}3, his words) in it, bold (Cole, 2020, \
         own words)."
    );
}

#[test]
fn a_citation_that_prints_nothing_leaves_no_trace_of_its_key() {
    let mla = json!({"style":"modern-language-association","bibliography":{"auto":false}});
    let v = compose("The year [-@a] holds.\n\n[-@a]\n\nSo [-@a, p. 3].", mla);
    let all = printed(&v).concat().join(" ");
    assert!(!all.contains('@') && all.contains("holds") && all.contains('3'), "{all}");
    let numeric = lines("As @far and @many say.", json!({"citations":{"style":"ieee"}}));
    assert_eq!(numeric[0], "As Ruiz [1] and Gil et\u{a0}al. [2] say.");
}

/// Edits taken at random in and around citations, works and notes. The
/// pages are always those of the same text composed from nothing.
/// `POSTEXT_SEQUENCES=n` multiplies them and `POSTEXT_SEED=n` changes them.
#[test]
fn random_edits_of_citations_match_a_fresh_book() {
    const PIECES: [&str; 22] = [
        "[@a]",
        "[-@b, p. 3]",
        "@c",
        "@a [p. 2]",
        "[see *also* @b; @c]",
        "[@d]",
        "*",
        "[",
        "]",
        "@",
        ";",
        "\n\n",
        "[^n]",
        "\u{fdd0}",
        " and more",
        ", 2020",
        "Cole",
        "García",
        "{",
        "\"",
        "\n:::bibliography\n:::\n",
        "",
    ];
    const MORE: &str = "\n\n:::references{format=bibtex}\n@book{c, author={Cole, Ann}, title={A third book}, year=2020}\n\
        @book{d, author={Cole, Les}, title={Its sequel}, year=2020}\n:::\n";
    let env = |name: &str, other: u64| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(other);
    let mut seed = env("POSTEXT_SEED", 27) ^ 0x5eed_2800;
    let mut below = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    let engine = engine();
    for style in
        ["apa", "ieee", "chicago-notes-bibliography", "modern-language-association", "iso690-numeric-en", "oscola"]
    {
        let config = json!({"citations":{"style":style},"layout":{"layoutType":"single"},
            "page":{"width":{"value":90,"unit":"mm"},"height":{"value":110,"unit":"mm"}}});
        let texts = [
            format!(
                "# One\n\nThe first [@a] of *all [@b] the* books, as @c says.\n\nMore [@a; @c].[^n]\n\n[^n]: See [@b].{BIB}"
            ),
            format!("# Two\n\nAgain [@d] and @a [p. 4].\n\n> Quoted [@b, p. 2].\n\n- One [@c]\n- Two [@d]{MORE}"),
        ];
        let texts = texts.iter().enumerate().map(|(i, t)| Chapter::new(format!("{i}.md"), "", t.as_str())).collect();
        let doc = Document::book("Book", "en", texts, config).unwrap();
        let mut session = engine.session(doc).unwrap();
        let mut v = session.compose().unwrap();
        for n in 0..env("POSTEXT_SEQUENCES", 1) * 12 {
            let chapter = below(2);
            let text = v.document().chapter(chapter).unwrap().source.text().into_owned();
            let fit = |mut at: usize| {
                while !text.is_char_boundary(at) {
                    at -= 1;
                }
                at
            };
            let start = fit(below(text.len() + 1));
            let end = fit((start + [0, 0, 1, 3, 12][below(5)]).min(text.len())).max(start);
            let new = PIECES[below(PIECES.len())];
            let what = format!("{style} {n}: {chapter} {start}..{end} {new:?} in {text}");
            v = session.edit(Edit::new(&v, chapter, start..end, new)).unwrap().snapshot;
            let fresh = engine.compose(v.document()).unwrap();
            assert_eq!(printed(&v), printed(&fresh), "{what}");
            assert!(v.pages().eq(fresh.pages()), "{what}");
            assert_eq!(v.diagnostics(), fresh.diagnostics(), "{what}");
        }
    }
}
