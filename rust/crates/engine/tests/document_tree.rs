//! The document tree of 1.x written by the native engine. The stored part
//! of each tree comes from 1.x through `migration/tree/sample.py`.
//! `migration/tree/compare.py` compares every field of every case.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions, Snapshot};
use serde_json::{Value, json};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for (weight, italic, name) in
            [(400, false, "400"), (400, true, "400i"), (600, false, "600"), (700, false, "700"), (700, true, "700i")]
        {
            let Ok(bytes) = std::fs::read(format!("{ROOT}packages/postext-cli/fonts/{file}-{name}.ttf")) else {
                continue;
            };
            engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
        }
    }
    engine
}

fn compose(markdown: &str, config: Value, resources: Value) -> Snapshot {
    let locale = config["locale"].as_str().unwrap_or("en").to_owned();
    let manifest = json!({"id":"tree","name":"Tree","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":resources});
    let chapter = Chapter::new("a.md", "A", markdown);
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    engine().compose(&doc).unwrap()
}

/// The first field of the reference that the tree has otherwise.
fn differs(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            ((x.as_f64()? - y.as_f64()?).abs() > 0.02).then(|| format!("{path}: {x} is now {y}"))
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (x, y))| differs(&format!("{path}/{i}"), x, y))
        }
        (Value::Object(x), Value::Object(_)) => x.iter().find_map(|(k, x)| differs(&format!("{path}/{k}"), x, &b[k])),
        _ => (a != b).then(|| format!("{path}: {a} is now {b}")),
    }
}

#[test]
fn a_book_is_written_as_the_document_tree_of_1x() {
    let read = |file: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}rust/migration/{file}")).unwrap()).unwrap()
    };
    let (cases, sample) = (read("openers/chapter-rules.json"), read("tree/sample.json"));
    let mut bad = vec![];
    let mut seen = 0;
    for case in cases["cases"].as_array().unwrap() {
        let key = case["key"].as_str().unwrap();
        let Some(old) = sample.get(key) else { continue };
        seen += 1;
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let book = compose(case["markdown"].as_str().unwrap(), case["config"].clone(), resources);
        bad.extend(differs(key, old, &book.document_tree()));
    }
    assert_eq!(seen, sample.as_object().unwrap().len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_composed_page_is_written_as_the_document_tree_of_1x() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/composed-sample.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut bad = vec![];
    for case in &cases {
        let book = compose(case["markdown"].as_str().unwrap(), case["config"].clone(), case["resources"].clone());
        bad.extend(differs(case["key"].as_str().unwrap(), &case["tree"], &book.document_tree()));
    }
    assert!(cases.len() >= 60 && bad.is_empty(), "{}", bad.join("\n"));
}

/// Notes, marks, comics and objects beside the text, with the warnings for
/// those that cannot have it.
#[test]
fn the_details_of_a_page_are_written_as_in_the_document_tree_of_1x() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/detail-sample.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut bad = vec![];
    for case in &cases {
        let book = compose(case["markdown"].as_str().unwrap(), case["config"].clone(), case["resources"].clone());
        let mut tree = book.document_tree();
        let all = tree["contentWarnings"].as_array().cloned().unwrap_or_default();
        tree["wraps"] = all.into_iter().filter(|w| w["kind"] == "textWrap").collect();
        bad.extend(differs(case["key"].as_str().unwrap(), &case["tree"], &tree));
    }
    assert!(cases.len() >= 20 && bad.is_empty(), "{}", bad.join("\n"));
}

/// A part in a list of contents is drawn by its design, and one that opens no
/// page is still listed with the place where it ends.
#[test]
fn the_parts_of_a_book_are_in_its_tree() {
    let part = |n: &str, title: &str| {
        format!(
            ":::part{{number=\"{n}\" title=\"{title}\" page=false palette=\"main=#AA0000\"}}\n:::\n\n# After {title}\n\nWords.\n\n"
        )
    };
    let text = format!(":::toc\n\n{}{}", part("A", "The river"), part("B", "The sea"));
    let tree = compose(&text, json!({"locale":"en","toc":{"parts":{"enabled":true}}}), json!([])).document_tree();
    let marks = tree["partMarks"].as_array().unwrap();
    assert_eq!(marks.iter().map(|m| m["title"].as_str().unwrap()).collect::<Vec<_>>(), ["The river", "The sea"]);
    assert_eq!(marks[0]["palette"], json!({"main":"#aa0000"}));
    let columns = tree["pages"].as_array().unwrap().iter().flat_map(|p| p["columns"].as_array().unwrap());
    let rows: Vec<_> =
        columns.flat_map(|c| c["blocks"].as_array().unwrap()).filter(|b| b["tocPart"].is_object()).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1]["tocPart"]["number"], "B");
    let words = rows[1]["designOverlay"]["blocks"][0]["lines"][0]["text"].as_str().unwrap();
    assert!(words.contains("The sea"), "{words}");
}

/// A page small enough for a paragraph to cross to the next one.
fn small() -> Value {
    json!({"locale":"en","page":{"sizePreset":"custom","width":{"value":8,"unit":"cm"},"height":{"value":6,"unit":"cm"}},
        "layout":{"layoutType":"single"}})
}

#[test]
fn an_index_number_leads_to_the_page_of_its_own_mark() {
    let words = "the river goes down to the sea and the boats go with it ".repeat(12);
    let text = format!("Here :index[Alpha] {words} and there :index[Omega] it ends.\n\n:::index\n");
    let book = compose(&text, small(), json!([]));
    let tree = book.document_tree();
    let mut links = vec![];
    for page in tree["pages"].as_array().unwrap() {
        for block in page["columns"].as_array().unwrap().iter().flat_map(|c| c["blocks"].as_array().unwrap()) {
            for line in block["lines"].as_array().unwrap() {
                for s in line["segments"].as_array().unwrap() {
                    if let Some(link) = s["pageLink"].as_u64() {
                        links.push((s["text"].as_str().unwrap().trim().parse::<u64>().unwrap(), link));
                    }
                }
            }
        }
    }
    assert_eq!(links.len(), 2, "{links:?}");
    assert!(links[0].0 < links[1].0, "{links:?}");
    assert!(links.iter().all(|(label, page)| *label == page + 1), "{links:?}");
}

#[test]
fn a_reference_in_superscript_stays_a_link() {
    let config = json!({"locale":"en","citations":{"style":"vancouver"},
        "references":[{"id":"doe","type":"book","title":"A book","author":[{"family":"Doe","given":"J"}],"issued":{"date-parts":[[2020]]}}]});
    let book = compose("One claim.^[a link](https://example.org)^ And more.\n", config, json!([]));
    let linked = book.document_tree()["pages"][0].to_string().contains("https://example.org");
    assert!(linked);
}

/// Names lead to the titles first and then to the marks of the text, each at
/// the line that shows it. A container is known by its first words, a poem
/// and a plain listing are no destinations.
#[test]
fn the_named_places_of_a_book_are_the_ones_of_1x() {
    let text = "# One {#one}\n\nSee [a *place*]{#a} here.\n\n:::callout{#box title=\"Box\"}\nInside.\n:::\n\n\
        ```js {#code}\nlet a = 1;\n```\n\n:::verse{#poem}\nA line\n:::\n\n## Two :ref{id=\"a\"} {#two}\n\n\
        :ref{id=\"a\"}, :ref{id=\"box\"}, :ref{id=\"code\"}, :ref{id=\"poem\"} and :ref{id=\"one\" text=\"my own words\"}.\n";
    let levels = json!([{"level":1,"numberingTemplate":"{1}"},{"level":2,"numberingTemplate":"{1}.{2}"}]);
    let book = compose(text, json!({"locale":"en","headings":{"levels":levels}}), json!([]));
    let tree = book.document_tree();
    let names: Vec<_> = tree["anchors"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(names, ["one", "two", "a", "box"]);
    let columns = tree["pages"].as_array().unwrap().iter().flat_map(|p| p["columns"].as_array().unwrap());
    let blocks: Vec<_> = columns.flat_map(|c| c["blocks"].as_array().unwrap()).collect();
    let line = |b: &Value| b["lines"][0].clone();
    let inside = blocks.iter().find(|b| b["lines"][0]["text"] == "Inside.").unwrap();
    assert_eq!(tree["anchors"][3]["x"], line(inside)["bbox"]["x"]);
    assert_eq!(tree["anchors"][3]["y"], line(inside)["bbox"]["y"]);
    // The number of a title is not what a reference of it prints.
    let two = blocks.iter().find(|b| b["headingLevel"] == 2).unwrap();
    assert_eq!(two["numberPrefix"], "1.1");
    let last = blocks.last().unwrap()["lines"].as_array().unwrap();
    let cited: Vec<_> = last
        .iter()
        .flat_map(|l| l["segments"].as_array().unwrap())
        .filter(|s| s["refResourceId"].is_string() && s["kind"] == "text")
        .map(|s| (s["text"].as_str().unwrap(), s["refAnchor"] == true, s["refContinues"] == true))
        .collect();
    let expected = [
        ("a", true, false),
        ("place", true, true),
        ("Box", true, false),
        ("?", false, false),
        ("?", false, false),
        ("my", true, false),
        ("own", true, true),
        ("words", true, true),
    ];
    assert_eq!(cited, expected);
}

/// Brackets, folded notes, kanbun marks and note calls over the line are
/// segments of their own, and the words after them keep their looks.
#[test]
fn annotations_are_segments_of_their_line() {
    let segments = |text: &str, config: Value| -> Vec<Value> {
        let tree = compose(text, config, json!([])).document_tree();
        tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0]["segments"].as_array().unwrap().clone()
    };
    let find = |all: &[Value], key: &str| all.iter().find(|s| !s[key].is_null()).unwrap().clone();
    let plain = json!({"locale":"en"});

    let title = segments("A :book[title] and *more*.", plain.clone());
    let added: Vec<_> = title.iter().filter(|s| s["inserted"] == true).map(|s| s["text"].as_str().unwrap()).collect();
    assert_eq!(added.len(), 2, "{title:?}");
    assert!(title.iter().any(|s| s["text"] == "more" && s["italic"] == true), "{title:?}");

    let folded = segments("Some :warichu[words in two rows]{open=( close=)} here.", plain.clone());
    let note = find(&folded, "warichu");
    assert_eq!(note["text"], "words in two rows");
    let rows = [&note["warichu"]["upper"], &note["warichu"]["lower"]].map(|r| r.as_str().unwrap());
    assert_eq!(rows.concat(), "words in two rows");
    assert!(note["warichu"]["upperDy"].as_f64() < note["warichu"]["lowerDy"].as_f64());
    assert!(folded.iter().all(|s| s["width"].as_f64().unwrap() >= 0.), "{folded:?}");

    let marked = segments("Some :kunten[word]{kaeri=a okuri=b} here.", plain);
    let word = find(&marked, "kunten");
    assert_eq!(
        (&word["text"], &word["kunten"]["kaeri"], &word["kunten"]["okuri"]),
        (&json!("word"), &json!("a"), &json!("b"))
    );
    assert!(marked.iter().any(|s| s["autospace"] == true && s["kind"] == "space"));

    let called =
        segments("A word[^a] here.\n\n[^a]: Note.", json!({"locale":"en","footnotes":{"markerPosition":"side"}}));
    let call = find(&called, "sideMarker");
    assert_eq!((&call["text"], &call["footnoteId"], &call["width"]), (&json!("1"), &json!("a"), &json!(0.)));
}

/// A line that asks for more than three times its spaces stays ragged, also
/// when it holds a note in two rows.
#[test]
fn a_line_with_a_folded_note_can_stay_ragged() {
    let text = "She said :warichu[a small note about the market] and then went on her way.";
    let mut config = small();
    config["bodyText"] = json!({"textAlign":"justify"});
    let (mut seen, mut full) = (0, 0);
    for width in 50..90 {
        config["page"]["width"]["value"] = json!(width as f64 / 10.);
        let book = compose(text, config.clone(), json!([]));
        for line in book.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter()) {
            let line = &line.line;
            assert!(line.space_ratio.is_none_or(|r| r <= 3.) || line.last, "{}", line.text);
            assert!(line.space_ratio.is_none() || line.ragged_space_ratio.is_none());
            seen += usize::from(line.cells && line.ragged_space_ratio.is_some());
            // The spaces of any other line fill it.
            if line.cells && line.space_ratio.is_some() {
                assert!(
                    (line.advance - line.measure).abs() < 0.1,
                    "{}: {} of {}",
                    line.text,
                    line.advance,
                    line.measure
                );
                full += 1;
            }
        }
    }
    assert!(seen > 0 && full > 0);
}

#[test]
fn a_strip_has_its_grid_its_words_and_the_text_of_its_panels() {
    let text = "Before é.\n\n:::strip{split=\"* | *\" height=40mm span=page type=figure caption=\"A *strip*\"}\n\
        ::panel\nana: Look!\n::panel{text}\nSome *text* here.\n\nAnd more.\n:::\n\nAfter.\n";
    let tree =
        compose(text, json!({"bodyText":{"fontFamily":"EB Garamond"}, "layout":{"layoutType":"single"}}), json!([]))
            .document_tree();
    let page = &tree["pages"][0];
    let blocks = page["columns"][0]["blocks"].as_array().unwrap();
    let strip = &blocks[1];
    // The box of a strip across the page counts, even on a page of one column.
    let numbers: Vec<_> = blocks.iter().map(|b| b["contentIndex"].as_u64().unwrap()).collect();
    assert_eq!(numbers, [0, 2, 8]);
    let units: Vec<u16> = text.encode_utf16().collect();
    let slice = |v: &Value| {
        let at = |key: &str| v[key].as_u64().unwrap() as usize;
        String::from_utf16(&units[at("sourceStart")..at("sourceEnd")]).unwrap()
    };
    let comic = &strip["comic"];
    assert!(slice(comic).starts_with(":::strip") && slice(comic).ends_with(":::"));
    let balloon = &comic["balloons"][0];
    assert_eq!((slice(balloon).as_str(), &balloon["elementId"]), ("ana: Look!", &json!("cm0:p1:b0")));
    let places = balloon["text"][0]["sourceMap"].as_array().unwrap();
    let read: Vec<u16> = places.iter().map(|n| units[n.as_u64().unwrap() as usize]).collect();
    assert_eq!(String::from_utf16(&read).unwrap(), "Look!");
    assert_eq!(comic["panels"][0]["bbox"]["y"], 0.);
    // The room of the art comes before the caption.
    let own = &strip["stripCaption"];
    assert_eq!((&own["firstLine"], &own["position"], &own["number"]), (&json!(1), &json!("below"), &json!("1")));
    assert_eq!(strip["lines"][0]["bbox"]["height"], comic["frame"]["height"]);
    let floats = page["floats"].as_array().unwrap();
    let ids: Vec<_> = floats.iter().map(|b| b["id"].clone()).collect();
    assert_eq!(comic["frames"][1]["blockIds"], json!(ids));
    let numbers: Vec<_> = floats.iter().map(|b| b["contentIndex"].as_u64().unwrap()).collect();
    assert_eq!(numbers, [4, 5, 6]);
    assert_eq!(slice(&floats[0]), "Some *text* here.\n\nAnd more.");
}

#[test]
fn the_marks_of_a_line_keep_their_form() {
    let styles = json!([
        {"id":"round","borderRadius":{"value":0.3,"unit":"em"},"paddingX":{"value":2,"unit":"px"},"opacity":50},
        {"id":"rough","rough":60},
        {"id":"wave","backgroundEnabled":false,"line":{"style":"wavy"}},
        {"id":"dash","backgroundEnabled":false,"line":{"style":"dashed"}},
        {"id":"dott","backgroundEnabled":false,"line":{"style":"dotted"}},
        {"id":"dbl","backgroundEnabled":false,"line":{"style":"double"}}
    ]);
    let mut config = small();
    config["page"]["height"]["value"] = 20.into();
    config["markStyles"] = styles;
    config["bodyText"] = json!({"textAlign":"center","firstLineIndent":{"value":0,"unit":"px"}});
    let words = |style: &str| format!("One :mark[few]{{style={style}}} words.\n\n");
    let text = ["round", "rough", "wave", "dash", "dott", "dbl"].map(words).concat() + "One :dots[a]{style=circle}.\n";
    let tree = compose(&text, config, json!([])).document_tree();
    let blocks = tree["pages"][0]["columns"][0]["blocks"].as_array().unwrap();
    let line = |n: usize| &blocks[n]["lines"][0];
    let round = &line(0)["highlights"][0];
    assert_eq!(round["opacity"], 0.5);
    assert_eq!(round["color"].as_str().unwrap().len(), 7);
    assert!(round["radiusLeft"].as_f64().unwrap() > 0. && round["radiusLeft"] == round["radiusRight"]);
    // The first word starts where the centred line does.
    let widths =
        |l: &Value| l["segments"].as_array().unwrap().iter().take(2).map(|s| s["width"].as_f64().unwrap()).sum::<f64>();
    let room = (blocks[0]["bbox"]["width"].as_f64().unwrap() - line(0)["bbox"]["width"].as_f64().unwrap()) / 2.;
    assert!((round["x"].as_f64().unwrap() + 2. - room - widths(line(0))).abs() < 0.01);
    let rough = &line(1)["highlights"][0];
    let left = line(1)["bbox"]["x"].as_f64().unwrap() + rough["x"].as_f64().unwrap();
    assert_eq!((&rough["rough"], rough["seed"].as_f64().unwrap()), (&json!(0.6), left.round()));
    for (n, kind) in [(2, "wavy"), (3, "dashed"), (4, "dotted"), (5, "double"), (6, "circle")] {
        let mark = &line(n)["marks"][0];
        assert_eq!((&mark["kind"], mark["markLine"] == true), (&json!(kind), n < 6));
    }
    let wave = &line(2)["marks"][0];
    assert!(wave["wavelength"].as_f64() > wave["amplitude"].as_f64());
    assert_eq!(line(6)["marks"][0]["open"], true);
}

/// The first heading of a level that opens in a box also heads its page.
#[test]
fn a_chapter_that_starts_in_a_box_gives_the_running_title() {
    let config = json!({"locale":"en","calloutStyles":[{"id":"tip","name":"Tip"}],
        "header":{"elements":[{"kind":"text","id":"t","content":"{chapterTitle}","enabled":true,
            "placement":{"anchor":"topleft","inset":{"value":10,"unit":"mm"}}}]}});
    let book = compose("# Bees\n\n:::callout{style=tip}\n# Inside\n\nWords.\n:::\n\nMore.", config, json!([]));
    let titles: Vec<_> = book.pages().map(|p| book.document_tree()["pages"][p.index]["header"].to_string()).collect();
    assert!(titles.last().unwrap().contains("Inside"), "{titles:?}");
}
