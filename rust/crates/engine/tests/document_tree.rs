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
