//! Text the engine writes or changes before it sets a page: counters in
//! words, addresses of links in notes, ornaments and references.
#![cfg(feature = "publication")]
use postext_engine::{Document, Engine, Snapshot};
use serde_json::{Value, json};

fn compose(text: &str, config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    engine.compose(&Document::markdown(text).with_config(config).unwrap()).unwrap()
}

/// The printed lines of a document, joined with a bar.
fn printed(text: &str, config: Value) -> String {
    let view = compose(text, config);
    let lines: Vec<_> = view.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect();
    lines.join("|")
}

#[test]
fn a_thematic_break_sets_its_ornament() {
    let text = "One.\n\n***\n\nTwo.";
    let ornament = |own: Value| json!({"bodyText":{"sectionBreak":own}});
    assert_eq!(printed(text, json!({})), "One.|Two.");
    assert_eq!(printed(text, ornament(json!({"design":"space","ornament":"x"}))), "One.|Two.");
    assert_eq!(printed(text, ornament(json!({"design":"ornament"}))), "One.|* * *|Two.");
    assert_eq!(printed(text, ornament(json!({"design":"ornament","ornament":" ~ "}))), "One.|~|Two.");
}

#[test]
fn the_ornament_is_centred_and_the_next_paragraph_keeps_its_indent() {
    let view = compose(
        "# H\n\nOne.\n\n---\n\nTwo.",
        json!({"layout":{"layoutType":"single"},"bodyText":{"indentAfterHeading":false,"sectionBreak":{"design":"ornament"}}}),
    );
    let page = view.pages().next().unwrap();
    let left: Vec<_> = page.lines().map(|(f, l)| f.bounds.x + l.advance_bounds().x).collect();
    let [_, first, ornament, next] = left[..] else { panic!("{left:?}") };
    assert!(first < next && next < ornament, "{left:?}");
}

#[test]
fn blank_lines_of_a_thematic_break() {
    let height = |n: Value| {
        let view = compose(
            "One.\n\n***\n\nTwo.",
            json!({"layout":{"layoutType":"single"},"bodyText":{"sectionBreak":{"lines":n}}}),
        );
        let page = view.pages().next().unwrap();
        let ys: Vec<_> = page.lines().map(|(f, l)| f.bounds.y + l.bounds.y).collect();
        ys[1] - ys[0]
    };
    let (one, three) = (height(json!(1)), height(json!(3)));
    assert!((three / one - 2.).abs() < 0.01, "{one} {three}");
}

#[test]
fn links_print_their_address_in_notes() {
    let text = "See [the site](https://www.example.org/a/) here.";
    let inline = printed(text, json!({"links":{"print":"inline"}}));
    assert!(inline.contains("the site (https://www.example.org/a/)"), "{inline}");
    let notes = printed(text, json!({"links":{"print":"notes"}}));
    assert!(notes.contains("the site1") && notes.contains("example.org/a"), "{notes}");
}

#[test]
fn a_note_with_a_code_exports_its_address_alone() {
    use postext_engine::Format;
    let view = compose(
        "See [the site](https://www.example.org/a/) here.",
        json!({"links":{"print":"notes","show":"both"},"layout":{"layoutType":"single"}}),
    );
    let html = String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    let note = html.split("doc-footnote").nth(1).expect(&html);
    let note = &note[..note.find("</aside>").or_else(|| note.find("</li>")).unwrap_or(note.len())];
    assert!(note.contains("example.org/a") && !note.contains("<br"), "{note}");
}

#[test]
fn counters_in_words() {
    for (locale, printed_as) in [("en", "two"), ("es", "dos"), ("fr", "deux")] {
        let level = json!({"level":1,"numberingTemplate":"Chapter {1:words}"});
        let text = printed("# First\n\n# Second", json!({"locale":locale,"headings":{"levels":[level]}}));
        assert!(text.contains(&format!("Chapter {printed_as} Second")), "{text}");
    }
}

#[test]
fn a_narrow_space_the_face_lacks_is_half_a_word_space() {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond-400.ttf"), ("Open Sans", "OpenSans-400.ttf")] {
        let path = format!("{}/../../../packages/postext-cli/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        engine.register_font(family, std::fs::read(path).unwrap()).unwrap();
    }
    let width = |text: &str| {
        let doc = Document::markdown(text).with_config(json!({"bodyText":{"fontFamily":"EB Garamond"}})).unwrap();
        let view = engine.compose(&doc).unwrap();
        view.pages().next().unwrap().lines().next().unwrap().1.advance_bounds().width
    };
    let (none, narrow, full) = (width("ab"), width("a\u{202f}b"), width("a\u{a0}b"));
    assert!(((narrow - none) * 2. - (full - none)).abs() < 0.01, "{none} {narrow} {full}");
}

fn narrow() -> Value {
    json!({"layout":{"layoutType":"single"},"locale":"en","page":{"sizePreset":"custom",
        "width":{"value":80,"unit":"mm"},"height":{"value":150,"unit":"mm"},
        "margins":{"left":{"value":10,"unit":"mm"},"right":{"value":10,"unit":"mm"}}}})
}

#[test]
fn a_line_may_end_at_a_dash_that_closes_a_run() {
    let ends = |dash: &str| {
        (0..40).any(|n| {
            let text = format!("The bar holds, on the left {} panels{dash}**Books** and words", "i".repeat(n));
            printed(&text, narrow()).contains(&format!("panels{dash}|Books"))
        })
    };
    assert!(ends("—") && ends("–"));
    assert!(!ends("/"));
}

#[test]
fn a_passage_is_divided_in_its_language() {
    let words = "gouvernement apanages ".repeat(12);
    let plain = printed(&words, narrow());
    let passage = printed(&format!(":ltr[{}]{{lang=fr}}", words.trim()), narrow());
    assert_ne!(plain, passage);
    assert!(passage.contains("gouver-|nement") || passage.contains("gou-|vernement"), "{passage}");
}

/// Lines of every page after an edit and in a fresh composition.
fn edited(text: &str, config: Value, find: &str, put: &str) -> [Vec<String>; 2] {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let set = |view: &Snapshot| -> Vec<String> {
        view.pages()
            .flat_map(|p| p.lines())
            .map(|(f, l)| {
                format!("{:.2} {:.2} {}", f.bounds.x + l.advance_bounds().x, f.bounds.y + l.bounds.y, l.text())
            })
            .collect()
    };
    let doc = |text: &str| Document::markdown(text).with_config(config.clone()).unwrap();
    let mut session = engine.session(doc(text)).unwrap();
    let view = session.compose().unwrap();
    let at = text.find(find).unwrap();
    let edit = postext_engine::Edit::new(&view, 0, at..at + find.len(), put);
    let update = session.edit(edit).unwrap().snapshot;
    [set(&update), set(&engine.compose(&doc(&text.replacen(find, put, 1))).unwrap())]
}

#[test]
fn an_edit_that_adds_a_link_prints_its_address() {
    let text = "First words.\n\nSee the site.\n\nLast [page](https://b.org/) here.";
    for print in ["inline", "notes"] {
        let config = json!({"links":{"print":print,"show":"both"},"layout":{"layoutType":"single"}});
        for (find, put) in
            [("the site", "[it](https://a.org/x)"), ("[page](https://b.org/)", "page"), ("here", "there")]
        {
            let [update, fresh] = edited(text, config.clone(), find, put);
            assert_eq!(update, fresh, "{print} {put}");
        }
    }
}

#[test]
fn an_edit_that_widens_the_numbers_moves_the_deeper_lists() {
    let text = "1. One\n   1. inner\n\nBetween.\n\n9. nine";
    let [update, fresh] =
        edited(text, json!({"layout":{"layoutType":"single"}}), "9. nine", "9. nine\n10. ten\n11. more");
    assert_eq!(update, fresh);
}

#[test]
fn a_title_replaced_by_its_number_calls_no_note() {
    let level = json!({"level":1,"numberingTemplate":"{1:Words}","numberPosition":"replace"});
    let text = printed(
        "# Title[^a]\n\nWords[^b].\n\n[^a]: Of the title.\n\n[^b]: Of the text.",
        json!({"locale":"en","headings":{"levels":[level]}}),
    );
    assert!(!text.contains("title") && text.contains("Words1.") && text.contains("Of the text"), "{text}");
}

#[test]
fn a_code_leaves_room_for_the_text_of_its_note() {
    let far = json!({"value":400,"unit":"mm"});
    let links = json!({"print":"notes","show":"both","qr":{"size":far,"gap":far}});
    let text = printed("See [the site](https://a.org/b).", json!({"links":links,"layout":{"layoutType":"single"}}));
    assert!(text.contains("https"), "{text}");
}

#[test]
fn a_link_symbol_stays_inside_the_column_that_receives_its_note() {
    let text = "The river rises in the hills\n\nThen the end.[^n] See \
        [the first site](https://a.org/first/cite/2026/test/news/more) and \
        [the other](https://b.org/second/place/New-York/city).\n\n[^n]: A small note.";
    for (direction, side) in [("ltr", "end"), ("rtl", "end"), ("ltr", "start"), ("rtl", "start")] {
        let view = compose(
            text,
            json!({
                "direction":direction,
                "page":{"sizePreset":"custom","width":{"value":120,"unit":"mm"},"height":{"value":110,"unit":"mm"},"dpi":150},
                "layout":{"layoutType":"oneAndHalf"},
                "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"},"lineHeight":{"value":13,"unit":"pt"}},
                "footnotes":{"placement":"chapterEnd"},
                "links":{"print":"notes","show":"both","qr":{"size":{"value":14,"unit":"mm"},"gap":{"value":1,"unit":"mm"},"side":side}}
            }),
        );
        let mut keys = vec![];
        for page in view.pages() {
            for f in page.notes().filter(|f| f.first_line == 0) {
                let Some(code) = f.generated.as_ref().and_then(|g| g.code.as_deref()) else { continue };
                let col = page.columns[f.column].bounds;
                let x = f.bounds.x + code.offset;
                assert!(x >= col.x - 0.01 && x + code.side <= col.right() + 0.01, "{x} {col:?}");
                assert!(
                    code.side <= f.bounds.height + 0.01 && f.bounds.y + code.side <= col.bottom() + 0.01,
                    "{} {:?} {col:?}",
                    code.side,
                    f.bounds
                );
                keys.push(code.text.as_ref());
            }
        }
        assert_eq!(keys, ["https://a.org/first/cite/2026/test/news/more", "https://b.org/second/place/New-York/city"]);
    }
}

#[test]
fn a_long_address_continues_at_full_measure_without_repeating_the_symbol() {
    let a = "https://a.org/".to_owned() + &"full/file/path/part/".repeat(43);
    let b = "https://b.org/second/".to_owned() + &"place/edition/".repeat(28);
    let sentence = "The river rises in the hills and runs for many miles through a dry valley before it meets the sea.";
    let lead = sentence.split_whitespace().cycle().take(78).collect::<Vec<_>>().join(" ");
    let text =
        format!("{lead}\n\nThen the end.[^n] See [the first site]({a}) and [the other]({b}).\n\n[^n]: A small note.");
    let view = compose(
        &text,
        json!({
            "page":{"sizePreset":"custom","width":{"value":120,"unit":"mm"},"height":{"value":110,"unit":"mm"},"dpi":150},
            "layout":{"layoutType":"oneAndHalf"},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"},"lineHeight":{"value":13,"unit":"pt"}},
            "footnotes":{"placement":"chapterEnd"},
            "links":{"print":"notes","show":"both","qr":{"size":{"value":8,"unit":"mm"},"gap":{"value":1,"unit":"mm"},"side":"start"}}
        }),
    );
    let mut rendered = String::new();
    let mut continued = vec![];
    for page in view.pages() {
        for f in page.notes() {
            let col = page.columns[f.column].bounds;
            if f.first_line > 0 {
                continued.push(f.column);
                assert!((f.lines[0].bounds.x - col.x).abs() < 0.01);
            }
            for line in f.lines.iter() {
                assert!(line.bounds.right() <= col.right() + 1., "{:?} {col:?}", line.bounds);
                rendered.push_str(line.text());
            }
        }
    }
    assert_eq!(continued, [0, 1]);
    assert_eq!(rendered.matches(&a).count(), 1);
    assert_eq!(rendered.matches(&b).count(), 1);
    let tree = view.document_tree();
    let symbols = tree["pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["columns"].as_array().unwrap())
        .flat_map(|c| c["blocks"].as_array().unwrap())
        .flat_map(|b| b["lines"].as_array().unwrap())
        .filter_map(|line| line["qr"]["text"].as_str())
        .collect::<Vec<_>>();
    assert_eq!(symbols, [a.as_str(), b.as_str()]);
}

#[test]
fn an_address_keeps_its_order_in_right_to_left_text() {
    let config = json!({"direction":"rtl","layout":{"layoutType":"single"},"links":{"print":"inline"}});
    let view = compose("نص [نص](https://a.org/) نص.", config);
    let (_, line) = view.pages().next().unwrap().lines().next().unwrap();
    let left = |mark: &str| {
        let end = line.text().find(mark).unwrap() + mark.len();
        let at = line.text()[..end].encode_utf16().count() - 1;
        line.line.glyphs.iter().find(|g| g.cluster as usize == at).unwrap().origin.x
    };
    assert!(left("(h") < left("a.org") && left("a.org") < left("org/"), "{}", line.text());
}
#[test]
fn word_prints_an_ornament_once() {
    use postext_engine::Format;
    let view = compose("One.\n\n***\n\nTwo.", json!({"bodyText":{"sectionBreak":{"design":"ornament"}}}));
    for format in [Format::Docx, Format::DocxSemantic] {
        let files = postext_compress::unzip(&view.export(format).unwrap().bytes, 16 << 20).unwrap();
        let story = files.into_iter().find(|f| f.name == b"word/document.xml").unwrap().data;
        let story = String::from_utf8(story).unwrap();
        assert_eq!((story.matches("***").count(), story.contains("* * *")), (0, true), "{story}");
    }
}
