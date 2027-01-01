use postext_engine::{
    CancellationToken, Chapter, Document, Edit, Engine, Error, Parser, Source, Styles,
    exercises::{Answer, AnswerPolicy, Exercises, Verdict, normalize},
};
use serde_json::{Value, json};
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const SENTINELS: &str = include_str!("../../../migration/baseline/exercises.json");
fn cases() -> Vec<Value> {
    serde_json::from_str::<Value>(SENTINELS).unwrap()["cases"].as_array().unwrap().clone()
}
fn read(v: &Value) -> Exercises {
    let cfg = &v["config"];
    let lang = cfg["locale"].as_str().unwrap_or("en");
    let parsed = Parser::new().read(0, &Source::new(v["markdown"].as_str().unwrap()), cfg).unwrap();
    Exercises::read(&parsed, &Styles::resolve(cfg, lang).unwrap(), lang, &CancellationToken::new()).unwrap()
}
fn case(name: &str) -> Exercises {
    read(&cases().into_iter().find(|c| c["name"] == name).unwrap())
}
fn compatible(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| compatible(x, y)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| compatible(x, y)))
        }
        (Value::Number(a), Value::Number(b)) => (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-6,
        _ => a == b,
    }
}
#[test]
fn exercises_match_both_original_hosts() {
    let mut kinds = std::collections::BTreeSet::new();
    for row in cases() {
        let name = row["name"].as_str().unwrap();
        let ex = read(&row);
        let source = Source::new(row["markdown"].as_str().unwrap());
        let parsed = Parser::new().read(0, &source, &row["config"]).unwrap();
        assert_eq!(ex.all().len(), row["exercises"].as_array().unwrap().len(), "{name}");
        assert_eq!(ex.all(), read(&row).all(), "{name} must be reproducible");
        for (i, e) in ex.all().iter().enumerate() {
            kinds.insert(e.kind.name());
            assert_eq!(ex.at(e.start), Some(e));
            let start = Some(e.source(&parsed).unwrap().start.utf16 - parsed.front.body.utf16);
            let record = e.interchange(AnswerPolicy::Include, start);
            let expected = &row["exercises"][i];
            assert!(compatible(&record, expected), "{name} #{i}\n{record}\n{expected}");
            assert_eq!(e.points(), row["points"][i], "{name}");
            if ex.digital.interactive {
                assert!(compatible(&e.interchange(ex.digital.answers, start), &row["public"][i]), "{name} public")
            } else {
                assert!(row["public"].is_null());
            }
        }
        assert!(compatible(&ex.digital.interchange(), &row["exerciseDigital"]), "{name}");
    }
    assert_eq!(kinds.len(), 12);
}
#[test]
fn grading_and_capture_are_independent() {
    let ex = case("choice");
    let e = &ex.all()[0];
    assert_eq!(e.check("q2", Answer::Selection(&[2, 1])), Some(Verdict::Correct));
    assert_eq!(e.check("q2", Answer::Selection(&[1])), Some(Verdict::Incorrect));
    assert_eq!(e.check("q2", Answer::Selection(&[])), Some(Verdict::Unscored));
    assert_eq!(e.check("missing", Answer::Index(3)), None);
    assert_eq!(case("truefalse").all()[0].check("tf2", Answer::Text("×")), Some(Verdict::Correct));
    assert_eq!(case("open").all()[0].check("t1", Answer::Text("A plant.")), Some(Verdict::Unscored));
    assert_eq!(case("gaps").all()[0].check("g1", Answer::Text(" ¿ＡＺＵＲＥ？ ")), Some(Verdict::Correct));
    assert_eq!(case("order").all()[0].check("o1", Answer::Text("٠٣")), Some(Verdict::Correct));
    assert_eq!(normalize("Näïve  ‘２’\n  ۲١…"), "näïve '2' 21");
    let ex = case("wordsearch");
    let e = &ex.all()[0];
    let word = &e.slots[0];
    assert_eq!(e.check(&word.key, Answer::Ranges(&[&word.accept[1]])), Some(Verdict::Correct));
    assert_eq!(e.check(&word.key, Answer::Ranges(&[])), Some(Verdict::Unscored));
}
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e
}
fn book(markdown: &str, config: Value) -> Document {
    Document::book("Activities", "en", vec![Chapter::new("x.md", "", markdown)], config).unwrap()
}
#[test]
fn an_answer_edit_updates_the_index_and_preserves_old_keys() {
    let input = ":::exercise {type=gaps #fruit}\nComplete [[apple]].\n:::";
    let engine = engine();
    let mut s = engine.session(book(input, json!({}))).unwrap();
    let v = s.compose().unwrap();
    let i = input.find("apple").unwrap();
    let edit = Edit::new(&v, 0, i..i + 5, "peach");
    let after = s.edit(edit).unwrap().snapshot;
    assert_eq!(v.exercises().all()[0].key, "apple");
    assert_eq!(after.exercises().all()[0].key, "peach");
    assert_eq!(after.exercises().all(), engine.compose(after.document()).unwrap().exercises().all());
    let place = &after.exercises().all()[0].slots[0].places[0];
    assert_eq!(after.exercises().at(place.block).unwrap().anchor.as_deref(), Some("fruit"));
    assert!(!after.locations(place.block).is_empty());
}
#[test]
fn omit_precedes_teacher_and_keeps_solutions_out_of_publications() {
    let input = ":::exercise {type=gaps}\nComplete [[Camembert|Brie]].\n\n:::solution\nRoquefort.\n:::\n:::";
    let v =
        engine().compose(&book(input, json!({"exercises":{"edition":"teacher","digital":{"keys":"omit"}}}))).unwrap();
    let ex = v.exercises();
    assert_eq!(ex.all()[0].key, "Camembert");
    assert!(!ex.digital.teacher);
    let public = ex.all()[0].interchange(ex.digital.answers, None);
    assert!(public.get("solution").is_none());
    assert!(public["slots"][0].get("accept").is_none());
    let check =
        |s: &str| assert!(!["Camembert", "Brie", "Roquefort"].iter().any(|k| s.contains(k)), "key leak in {s:.80}");
    for read in v.reading_order() {
        if let Some(t) = read.text {
            check(&t.value)
        }
    }
    #[cfg(feature = "publication")]
    for f in [
        postext_engine::Format::Html,
        postext_engine::Format::HtmlReflowable,
        postext_engine::Format::Epub,
        postext_engine::Format::EpubFixed,
    ] {
        let p = v.export(f).unwrap();
        if p.bytes.starts_with(b"PK") {
            for entry in postext_compress::unzip(&p.bytes, 4_000_000).unwrap() {
                if let Ok(s) = std::str::from_utf8(&entry.data) {
                    check(s)
                }
            }
        } else {
            check(std::str::from_utf8(&p.bytes).unwrap())
        }
    }
}
#[test]
fn cancellation_before_drawing_or_grading() {
    let cfg = json!({});
    let parsed = Parser::new().read(0, &Source::new(":::exercise\nTest.\n:::"), &cfg).unwrap();
    let token = CancellationToken::new();
    token.cancel();
    assert!(matches!(
        Exercises::read(&parsed, &Styles::resolve(&cfg, "en").unwrap(), "en", &token),
        Err(Error::Cancelled)
    ));
}

#[test]
fn every_grid_owns_visible_cells_and_addressable_controls() {
    use postext_engine::exercises::Kind;
    let engine = engine();
    for row in cases() {
        let name = row["name"].as_str().unwrap();
        let v = engine.compose(&book(row["markdown"].as_str().unwrap(), row["config"].clone())).unwrap();
        for ex in v.exercises().all() {
            let fields = v.fields(ex.start).unwrap();
            let tables: Vec<_> = v
                .pages()
                .flat_map(|p| p.tables())
                .filter(|t| t.answer.as_ref().is_some_and(|s| s.exercise == ex.start))
                .collect();
            for g in &ex.grids {
                let t = tables.iter().find(|t| t.answer.as_ref().unwrap().id == g.area).unwrap();
                assert_eq!((t.rows, t.columns), (g.rows, g.columns), "{name}");
                assert!(t.bounds.width > 0. && t.bounds.height > 0.);
                assert_eq!(t.cells.len(), g.rows * g.columns);
                for (i, c) in t.cells.iter().enumerate() {
                    assert_eq!(c.content.as_ref(), g.cells[i], "{name}");
                    assert!(t.bounds.contains(c.bounds.center()), "{name} {:?}", c.bounds);
                }
            }
            for slot in &ex.slots {
                if slot.kind == postext_engine::exercises::SlotKind::Category {
                    continue;
                }
                let f = fields.iter().find(|f| f.slot.key == slot.key).unwrap_or_else(|| panic!("{name} {}", slot.key));
                assert!(f.bounds.width > 0. && f.bounds.height > 0., "{name} {} {:?}", slot.key, f.bounds);
                if matches!(ex.kind, Kind::Arithmetic | Kind::Crossword | Kind::Open | Kind::Scramble | Kind::Match) {
                    let found = v.field_at(f.location.page, f.bounds.center()).unwrap();
                    assert_eq!(found.slot.key, slot.key, "{name}");
                }
            }
            if !tables.is_empty() {
                assert!(
                    v.display_list(0)
                        .unwrap()
                        .commands
                        .iter()
                        .any(|c| matches!(c, postext_engine::Command::Path(postext_engine::Path::Contours(_), _)))
                );
            }
        }
    }
}

#[test]
fn answer_locations_follow_the_page_break_and_authored_anchor() {
    let v = engine()
        .compose(&book(
            "Page one.\n\n:::pagebreak\n\n:::exercise {type=open #reply lines=4}\nWrite here.\n:::",
            json!({}),
        ))
        .unwrap();
    let ex = &v.exercises().all()[0];
    let fields = v.fields(ex.start).unwrap();
    assert_eq!(fields.len(), 1);
    let f = &fields[0];
    assert_eq!(f.location.page, 1);
    assert_eq!(f.bounds.height, 4. * f.slot.line_pt.unwrap() * v.styles().page.dpi / 72.);
    assert!(v.field_at(0, f.bounds.center()).is_none());
    assert_eq!(v.field_at(1, f.bounds.center()).unwrap().key, "t1");
    assert_eq!(ex.storage_key("c2"), "c2:reply");
}

#[test]
fn reject_oversized_puzzles_before_allocating_the_board() {
    let v = engine().compose(&book(":::exercise {type=wordsearch size=999999999}\nFind.\n\n- WORLD\n:::", json!({})));
    assert!(matches!(v, Err(Error::Limit(_))));
}

/// Where the rows of a text start down the first page.
fn rows(text: &str) -> Vec<(String, f64)> {
    let px = |v: u32| json!({"value": v, "unit": "px"});
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let config = json!({
        "page": {"width": px(620), "height": px(760), "dpi": 100,
            "margins": {"top": px(60), "bottom": px(60), "left": px(60), "right": px(60)}},
        "layout": {"layoutType": "single"},
        "bodyText": {"fontFamily": "EB Garamond", "fontSize": px(14), "lineHeight": px(20)},
        "headings": {"fontFamily": "EB Garamond"}
    });
    let doc = Document::book("Test", "en", vec![Chapter::new("0.md", "Chapter", text)], config).unwrap();
    let book = engine.compose(&doc).unwrap();
    let lines = book.page(0).unwrap().fragments.iter().flat_map(|f| f.lines.iter());
    lines.map(|l| (l.text().to_owned(), l.bounds.y)).collect()
}

/// The words an exercise made part it from a list beside it, also through the
/// end of a box. The values are those of 1.x.
#[test]
fn a_list_beside_an_exercise_keeps_its_margins() {
    let at = |text: &str, words: &str| {
        let rows = rows(text);
        rows.iter().find(|r| r.0.contains(words)).unwrap_or_else(|| panic!("{rows:?}")).1
    };
    let list = "- first\n- second\n\n";
    let choice = ":::exercise{type=choice}\nPick.\n\n- [x] a\n- [ ] b\n:::\n\n";
    let items = ":::exercise{type=truefalse}\n- [x] a\n- [ ] b\n:::\n\n";
    for asked in [choice, items] {
        let after = at(&format!("{asked}{list}"), "first");
        assert!((after - 150.1).abs() < 0.01, "{after}");
        let boxed = at(&format!(":::callout\n{asked}:::\n\n{list}"), "first");
        assert!((boxed - 201.).abs() < 0.01, "{boxed}");
        let text = format!("Text.\n\n{list}{asked}");
        let second = at(&text, "second");
        assert!((second - 121.).abs() < 0.01, "{second}");
        let rows = rows(&text);
        let next = rows.iter().find(|r| r.1 > second + 1.).unwrap();
        assert!((next.1 - 194.).abs() < 0.01, "{rows:?}");
    }
}

const CAPITALS: &str = ":::exercise\nComplete the table.\n\n| Country | Capital |\n| --- | --- |\n| France | [[Paris]] |\n| Italy | [[Rome]] |\n\nSpain has [[Madrid]].\n:::";

#[test]
fn pipe_tables_and_prose_share_the_answer_order_and_locations() {
    let v = engine()
        .compose(&book(CAPITALS, json!({"exercises":{"edition":"teacher","digital":{"keys":"omit"}}})))
        .unwrap();
    let ex = &v.exercises().all()[0];
    assert_eq!(ex.kind.name(), "gaps");
    assert_eq!(ex.slots.iter().map(|s| s.accept[0].as_str()).collect::<Vec<_>>(), ["Paris", "Rome", "Madrid"]);
    assert_eq!(ex.slots[0].places[0].block, ex.slots[1].places[0].block);
    assert_ne!(ex.slots[0].places[0].block, ex.slots[2].places[0].block);
    let fields = v.fields(ex.start).unwrap();
    assert_eq!(fields.iter().map(|f| f.key).collect::<Vec<_>>(), ["g1", "g2", "g3"]);
    for f in &fields {
        assert_eq!(v.field_at(f.location.page, f.bounds.center()).unwrap().key, f.key);
    }
    let check = |s: &str| {
        for word in ["Paris", "Rome", "Madrid", "[[Paris]]", "[[Rome]]"] {
            assert!(!s.contains(word), "{word} in {:.170}", s);
        }
    };
    for r in v.reading_order() {
        if let Some(t) = r.text {
            check(&t.value);
        }
    }
    // The authoring index retains the key for separate export. No
    // answer may appear in the rest of the tree, including cell metadata.
    let mut tree = v.document_tree();
    let index = tree.as_object_mut().unwrap().remove("exercises").unwrap();
    assert_eq!(index[0]["key"], ex.key);
    check(&tree.to_string());
    #[cfg(feature = "publication")]
    for f in [
        postext_engine::Format::Html,
        postext_engine::Format::HtmlReflowable,
        postext_engine::Format::Epub,
        postext_engine::Format::EpubFixed,
    ] {
        let p = v.export(f).unwrap();
        let mut words = String::new();
        if p.bytes.starts_with(b"PK") {
            for entry in postext_compress::unzip(&p.bytes, 4_000_000).unwrap() {
                if let Ok(s) = std::str::from_utf8(&entry.data) {
                    words.push_str(s);
                }
            }
        } else {
            words = String::from_utf8(p.bytes).unwrap();
        }
        for word in ["Paris", "Rome", "Madrid"] {
            assert!(!words.contains(word), "{word} in {f:?}");
        }
        assert!(words.contains("Italy"), "missing table in {f:?}");
    }
}

#[test]
fn an_exercise_with_only_table_gaps_has_a_key_and_survives_an_edit() {
    let input = CAPITALS.replace("\n\nSpain has [[Madrid]].", "");
    let engine = engine();
    let mut session = engine.session(book(&input, json!({"exercises":{"edition":"teacher"}}))).unwrap();
    let old = session.compose().unwrap();
    let ex = &old.exercises().all()[0];
    assert_eq!(ex.kind.name(), "gaps");
    assert!(ex.key.contains("Paris") && ex.key.contains("Rome"));
    let at = input.find("Rome").unwrap();
    let next = session.edit(Edit::new(&old, 0, at..at + 4, "Roma")).unwrap().snapshot;
    assert_eq!(next.exercises().all()[0].slots[1].accept, ["Roma"]);
    assert_eq!(next.exercises().all(), engine.compose(next.document()).unwrap().exercises().all());
    assert_eq!(ex.slots[1].accept, ["Rome"]);
    #[cfg(feature = "publication")]
    for f in [postext_engine::Format::Html, postext_engine::Format::HtmlReflowable] {
        let html = String::from_utf8(next.export(f).unwrap().bytes).unwrap();
        assert!(html.contains("Paris") && html.contains("Roma"));
        assert!(!html.contains("[[Paris]]") && !html.contains("Rome"), "stale answer in {f:?}");
    }
}

#[test]
fn only_authored_gaps_in_kept_cells_are_answers() {
    let input = "| Outside | Cell |\n|---|---|\n| Else | [[plain]] |\n\n:::exercise\nTable: Caption\n\n| A | [[Head]] |\n| --- | --- |\n| 𐐀 \\| [[first\\|other]]{width=6} | `[[code]]`<br>[[next]] [[last]] | [[discarded]] |\n| Escape | \\[[literal]] |\n:::";
    let v = engine().compose(&book(input, json!({"exercises":{"digital":{"keys":"omit"}}}))).unwrap();
    let slots = &v.exercises().all()[0].slots;
    let labels: Vec<_> = slots.iter().map(|s| s.accept.join("/")).collect();
    assert_eq!(labels, ["Head", "first/other", "next", "last"]);
    let tree = v.document_tree().to_string();
    for word in ["plain", "code", "literal", "Caption"] {
        assert!(tree.contains(word), "{word}");
    }
    assert!(!tree.contains("first|other"));
}

#[test]
fn a_cell_answer_points_into_the_authored_row_in_utf16() {
    let source = ":::exercise\n\nTable: Maps 📖\n\n| A | [[Head]] |\n| --- | --- |\n| 𐐀 \\| [[first\\|other]]{width=6} | `[[code]]`<br>[[next]] [[last]] | [[discarded]] |\n| Escape | \\[[literal]] |\n:::";
    for input in [source.to_owned(), source.replace('\n', "\r\n")] {
        let parsed = Parser::new().read(0, &Source::new(input.clone()), &json!({})).unwrap();
        let data: Vec<_> = input.encode_utf16().collect();
        let mut written = vec![];
        for (i, b) in parsed.blocks().enumerate() {
            let base = parsed.range(i).unwrap().start.utf16;
            for span in b.text.spans.iter() {
                if matches!(&span.role,postext_engine::Inline::Object(name,_) if name.as_ref()=="gap") {
                    let r = b.text.original_range(span.range.clone()).unwrap();
                    written.push(String::from_utf16(&data[base + r.start..base + r.end]).unwrap());
                }
            }
        }
        assert_eq!(written, ["[[Head]]", "[[first\\|other]]{width=6}", "[[next]]", "[[last]]"]);
    }
}

#[cfg(feature = "publication")]
#[test]
fn scholarly_tables_and_paragraphs_respect_the_same_edition() {
    use postext_engine::{ExportOptions, Format};

    let text = CAPITALS.replace("Spain has [[Madrid]].", "Spain has [[Madrid]].\n\nChoose [[yellow|(green)]].");
    for (settings, teacher) in [
        (json!({}), false),
        (json!({"edition":"teacher"}), true),
        (json!({"edition":"teacher","digital":{"keys":"omit"}}), false),
    ] {
        let doc = book(&text, json!({"exercises":settings}));
        let source = doc.manuscript().unwrap();
        for format in [Format::Jats, Format::Bits] {
            let xml = source.scholarly(format, &ExportOptions::default()).unwrap().xml;
            for answer in ["Madrid", "Paris", "Rome"] {
                assert_eq!(xml.matches(answer).count(), usize::from(teacher), "{answer} in {format:?} with {settings}");
            }
            assert_eq!(xml.matches("________").count(), if teacher { 0 } else { 3 });
            assert!(xml.contains(if teacher { "Choose green." } else { "Choose (yellow / green)." }), "{xml}");
        }
    }
}
