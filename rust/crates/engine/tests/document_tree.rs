//! The document tree of 1.x written by the native engine. The stored part
//! of each tree comes from 1.x through `migration/tree/sample.py`.
//! `migration/tree/compare.py` compares every field of every case.
use postext_engine::{CONFIG_VERSION, Chapter, Edit, Engine, FontDescriptor, HeldTree, OpenOptions, Snapshot};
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
    let manifest = json!({"id":"tree","name":"Tree","version":2,"locale":&locale,"configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":resources});
    let chapter = Chapter::new("a.md", "A", markdown);
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    let mut engine = engine();
    // Only an Arabic book has these faces: in others they would lend letters.
    for (weight, name) in [(400, "Regular"), (700, "Bold")].into_iter().filter(|_| locale == "ar") {
        let bytes = std::fs::read(format!("{ROOT}apps/web/public/presets/alf-layla/fonts/Amiri-{name}.ttf")).unwrap();
        engine.register_font(FontDescriptor::new("Amiri").style(weight, false), bytes).unwrap();
    }
    engine.compose(&doc).unwrap()
}

/// The first field of the reference that the tree has otherwise.
fn differs(path: &str, a: &Value, b: &Value) -> Option<String> {
    compare_fields(path, a, b, &[])
}

// A field already asserted against both exact values needs no second comparison.
// Keep the two trees intact, including every field of the original 1.x sample.
fn compare_fields(path: &str, a: &Value, b: &Value, checked: &[String]) -> Option<String> {
    if checked.iter().any(|field| field == path) {
        return None;
    }
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            ((x.as_f64()? - y.as_f64()?).abs() > 0.02).then(|| format!("{path}: {x} is now {y}"))
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (x, y))| compare_fields(&format!("{path}/{i}"), x, y, checked))
        }
        (Value::Object(x), Value::Object(_)) => {
            x.iter().find_map(|(k, x)| compare_fields(&format!("{path}/{k}"), x, &b[k], checked))
        }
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

// A named frame and the box around it both address the paragraph that
// carries on into the next frame. The 1.x records stop at the previous
// complete child, sometimes just the opening fence (#2752).
fn partial_paragraph(case: &Value, tree: &Value) -> Vec<String> {
    let key = case["key"].as_str().unwrap();
    let records: &[_] = match key {
        "combined.mjs/columns-jump" => &[(0, 0, 0, 46, 1670)],
        "idml-magazine-pages-0" => &[(0, 1, 2, 5685, 6021), (1, 0, 0, 8043, 8379)],
        _ => return vec![],
    };
    let text = case["markdown"].as_str().unwrap();
    let mut checked = vec![];
    for &(page, frame, held, old, end) in records {
        for path in [format!("composed/frames/{frame}"), format!("floats/{held}")] {
            let field = format!("/pages/{page}/{path}/sourceEnd");
            assert_eq!(case["tree"].pointer(&field).unwrap(), old, "{key}{field}");
            assert_eq!(tree.pointer(&field).unwrap(), end, "{key}{field}");
            checked.push(format!("{key}{field}"));
        }
        assert_eq!(text.encode_utf16().nth(end), Some(b'\n'.into()));
    }
    checked
}

#[test]
fn a_composed_page_is_written_as_the_document_tree_of_1x() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/composed-sample.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut bad = vec![];
    for case in &cases {
        let book = compose(case["markdown"].as_str().unwrap(), case["config"].clone(), case["resources"].clone());
        let key = case["key"].as_str().unwrap();
        let actual = book.document_tree();
        let mut checked = partial_paragraph(case, &actual);
        if matches!(
            key,
            "#2785 a linked frame that takes nothing"
                | "#2785 a linked frame too short on the next page"
                | "#2785 columns that go on to another page"
        ) {
            // The stored 1.x sample gave both receiving frames the id of b (#2753).
            let pages = &actual["pages"];
            assert_eq!(pages[1]["composed"]["frames"][0]["id"], "cp0:a~1", "{key}");
            assert_eq!(pages[1]["composed"]["frames"][1]["id"], "cp0:b~1", "{key}");
            let sender = "/0/composed/frames/1/continuesTo";
            let tail = "/1/composed/frames/1/continuedFrom";
            for field in [sender, tail] {
                let old = case["tree"]["pages"].pointer(field);
                let current = pages.pointer(field);
                if key == "#2785 a linked frame too short on the next page" && field == tail {
                    assert!(old.is_none() && current.is_none(), "{key}");
                    continue;
                }
                let current = current.unwrap();
                assert_eq!(old.unwrap(), "cp0:b~1", "{key}");
                assert_eq!(current, "cp0:a~1", "{key}");
                checked.push(format!("{key}/pages{field}"));
            }
        }
        if matches!(
            key,
            "mixedfit.mjs/legend-linked-narrow"
                | "mixedfit.mjs/picture-linked-narrow"
                | "mixedfit.mjs/picture-linked-short"
        ) {
            // #2755. The resource is on the other side of the cut.
            let frames = &actual["pages"][0]["composed"]["frames"];
            let picture = case["markdown"].as_str().unwrap().find("::resource").unwrap();
            assert!(frames[0]["sourceEnd"].as_u64().unwrap() < picture as u64);
            assert_eq!(frames[1]["sourceStart"], picture);
            assert!(frames[0].get("imageScale").is_none(), "{key}");
            assert_eq!(frames[1]["imageScale"], 0.8, "{key}");
            assert_eq!(case["tree"]["pages"][0]["composed"]["frames"][0]["imageScale"], 0.8);
            checked.push(format!("{key}/pages/0/composed/frames/0/imageScale"));
        }
        bad.extend(compare_fields(key, &case["tree"], &actual, &checked));
    }
    assert!(cases.len() >= 60 && bad.is_empty(), "{}", bad.join("\n"));
}

/// Whether a title has words over a hole of its page. The stored part of a
/// tree does not tell the holes, which come from the settings.
fn title_over_hole(tree: &Value, cut: &Value) -> bool {
    let number = |v: &Value, key: &str| v[key].as_f64().unwrap();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let pages = list(&tree["pages"]);
    pages.iter().zip(list(&cut["pages"])).any(|(page, cut)| {
        let holes = list(&cut["dieCut"]["holes"]);
        let blocks = list(&page["columns"]).into_iter().flat_map(|c| list(&c["blocks"]));
        let lines = blocks.filter(|b| b["type"] == "heading").flat_map(|b| list(&b["lines"]));
        lines.map(|l| l["bbox"].clone()).any(|b| {
            holes.iter().any(|hole| {
                // Straight sides, so the points of the outline are its corners.
                let side = |key: &str| {
                    let all: Vec<_> = list(hole).iter().filter_map(|p| p[key].as_f64()).collect();
                    (all.iter().copied().fold(f64::MAX, f64::min), all.into_iter().fold(f64::MIN, f64::max))
                };
                let ((left, right), (top, foot)) = (side("x"), side("y"));
                let (x, y) = (number(&b, "x"), number(&b, "y"));
                x < right - 1.
                    && x + number(&b, "width") > left + 1.
                    && y < foot - 1.
                    && y + number(&b, "height") > top + 1.
            })
        })
    })
}

/// Faults that whole books showed: boxes across the page, figures that a box
/// names, figures of the margin in their order, pictures and lists that fill a
/// column, notes at the end of a chapter, addresses and slashes in the text.
/// 1.x prints the title of a case with `overHole` over a hole that begins
/// under its head: this engine has to set it elsewhere.
#[test]
fn the_pages_of_whole_books_are_laid_out_as_in_1x() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/book-sample.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut bad = vec![];
    for case in &cases {
        let book = compose(case["markdown"].as_str().unwrap(), case["config"].clone(), case["resources"].clone());
        let (key, tree) = (case["key"].as_str().unwrap(), book.document_tree());
        let other = differs(key, &case["tree"], &tree);
        if case["overHole"] == true {
            assert!(
                title_over_hole(&case["tree"], &tree) && !title_over_hole(&tree, &tree) && other.is_some(),
                "{key}"
            );
            continue;
        }
        bad.extend(other);
    }
    assert!(cases.len() >= 20 && bad.is_empty(), "{}", bad.join("\n"));
}

/// Notes, marks, comics and objects beside the text, with the warnings for
/// those that cannot have it.
// A closing group called from the notes used to rise past its own
// callers. In "notes single" it covers both calls. Preserve the 1.x
// positions and check every displaced coordinate separately (#2858).
fn closing_figures(case: &Value, tree: &Value) -> Vec<String> {
    let key = case["key"].as_str().unwrap();
    let moves: &[(usize, usize, f64, f64)] = match key {
        "notes single" => &[(0, 0, 736.220, 1661.220), (0, 1, 1061.220, 2011.220), (0, 2, 1336.220, 2311.220)],
        "chapters single" => &[(0, 0, 836.220, 2311.220), (2, 0, 686.220, 1957.304), (2, 1, 1063.637, 2361.220)],
        "placed wide" => &[(0, 0, 786.220, 2311.220)],
        _ => return vec![],
    };
    let mut checked = vec![];
    for &(page, figure, old, new) in moves {
        let path = format!("/pages/{page}/floats/{figure}");
        let value = |v: &Value, field: &str| v.pointer(&format!("{path}/{field}")).unwrap().as_f64().unwrap();
        let before = &case["tree"];
        assert!((value(before, "bbox/y") - old).abs() < 0.001);
        assert!((value(tree, "bbox/y") - new).abs() < 0.001);
        let note = &tree["pages"][page]["footnoteAreas"][0]["bbox"];
        assert!(note["y"].as_f64().unwrap() + note["height"].as_f64().unwrap() < new);
        checked.push(format!("{key}{path}/bbox/y"));
        let cells = "resourceBlock/table/cells";
        if let Some(rows) = before.pointer(&format!("{path}/{cells}")).and_then(Value::as_array) {
            for i in 0..rows.len() {
                for field in ["rect/y", "lines/0/bbox/y", "lines/0/baseline"] {
                    let name = format!("{cells}/{i}/{field}");
                    let delta = value(tree, &name) - value(before, &name);
                    assert!((delta - (new - old)).abs() < 0.002, "{key}{path}/{name}");
                    checked.push(format!("{key}{path}/{name}"));
                }
            }
        }
    }
    checked
}

// The imported thread occupies the foot on leaves 5, 6 and 11. Check
// the original and new sheet of each displaced definition (#2865).
fn threaded_notes(case: &Value, tree: &Value) -> Vec<String> {
    let key = case["key"].as_str().unwrap();
    if key != "idml-book-flow-0" {
        return vec![];
    }
    let old = &case["tree"]["pages"];
    let new = &tree["pages"];
    let near = |value: &Value, wanted: f64| assert!((value.as_f64().unwrap() - wanted).abs() < 0.002, "{value}");
    let mut checked = Vec::new();
    for (from, to, id, left) in [(4, 6, "n1", 225.), (10, 11, "n3", 175.004)] {
        let old_note = old[from]["floats"].as_array().unwrap().last().unwrap();
        let new_note = new[to]["floats"].as_array().unwrap().last().unwrap();
        assert_eq!(old_note["footnoteNote"], id);
        assert_eq!(new[to]["footnoteAreas"][0]["noteIds"], json!([id]));
        let top = &new[to]["footnoteAreas"][0]["bbox"]["y"];
        near(top, 2143.019);
        for i in from..=to {
            let bottom = new[i]["floats"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|o| o["footnoteNote"].is_null())
                .flat_map(|o| o["lines"].as_array().unwrap())
                .map(|line| line["bbox"]["y"].as_f64().unwrap() + line["bbox"]["height"].as_f64().unwrap())
                .fold(0., f64::max);
            assert_eq!(bottom <= top.as_f64().unwrap(), i == to);
        }
        let moved = ["/bbox/x", "/lines/0/bbox/x"].map(|field| {
            near(old_note.pointer(field).unwrap(), 225.);
            near(new_note.pointer(field).unwrap(), left);
            format!("{id}{field}")
        });
        assert_eq!(compare_fields(id, old_note, new_note, &moved), None);
        for i in [from, to] {
            let height = "/columns/0/bbox/height";
            near(old[i].pointer(height).unwrap(), if i == from { 1918.019 } else { 2005.311 });
            near(new[i].pointer(height).unwrap(), if i == to { 1918.019 } else { 2005.311 });
            checked.push(format!("{key}/pages/{i}{height}"));
            let before = old[i]["floats"].as_array().unwrap();
            let after = new[i]["floats"].as_array().unwrap();
            assert_eq!(before.len() - usize::from(i == from), after.len() - usize::from(i == to));
            for (a, b) in before.iter().zip(after) {
                assert_eq!(differs(key, a, b), None);
            }
            checked.push(format!("{key}/pages/{i}/floats"));
        }
    }
    checked
}

#[test]
fn the_details_of_a_page_are_written_as_in_the_document_tree_of_1x() {
    let mut cases: Vec<Value> = vec![];
    // The second file has pages as the IDML import writes them, and the third
    // paragraphs that say where their lines end. The last one has the smallest
    // documents of words, notes and closing pages that once came out otherwise.
    for file in ["detail-sample", "idml-sample", "breaks-sample", "named-sample", "words-sample"] {
        let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/{file}.json")).unwrap();
        cases.extend(serde_json::from_str::<Vec<Value>>(&text).unwrap());
    }
    let mut bad = vec![];
    for case in &cases {
        let book = compose(case["markdown"].as_str().unwrap(), case["config"].clone(), case["resources"].clone());
        let mut tree = book.document_tree();
        let all = tree["contentWarnings"].as_array().cloned().unwrap_or_default();
        tree["wraps"] = all.iter().filter(|w| w["kind"] == "textWrap").cloned().collect();
        let told = ["resourceMoved", "designTextTruncated"].map(Value::from);
        tree["notices"] = all.into_iter().filter(|w| told.contains(&w["kind"])).collect();
        let mut checked = partial_paragraph(case, &tree);
        checked.extend(closing_figures(case, &tree));
        checked.extend(threaded_notes(case, &tree));
        bad.extend(compare_fields(case["key"].as_str().unwrap(), &case["tree"], &tree, &checked));
    }
    assert!(cases.len() >= 194 && bad.is_empty(), "{}", bad.join("\n"));
}

/// A box beside the text takes no room of its column: the notice of a figure
/// that moved on has the room before it. After a wrapped box in a later column
/// there is none. The values are those of 1.x.
#[test]
fn a_moved_figure_is_told_past_the_boxes_of_the_side_column() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/openers/chapter-rules.json")).unwrap();
    let rules: Value = serde_json::from_str(&text).unwrap();
    let all = rules.as_array().or(rules["cases"].as_array()).unwrap();
    for (key, room) in [
        ("side: a wide box right under a page-wide figure", vec![("f1", 170)]),
        ("side: words beside a figure on a page of its own", vec![("f1", 279)]),
        ("kinds: notice of a moved figure with the room of an earlier page", vec![]),
    ] {
        let case = all.iter().find(|c| c["key"] == key).unwrap();
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let book = compose(case["markdown"].as_str().unwrap(), case["config"].clone(), resources);
        let tree = book.document_tree();
        let told = tree["contentWarnings"].as_array().into_iter().flatten().filter(|w| w["kind"] == "resourceMoved");
        let told: Vec<_> = told.map(|w| (w["resourceId"].as_str().unwrap(), w["emptyPx"].as_u64().unwrap())).collect();
        assert_eq!(told, room, "{key}");
    }
}

#[test]
fn a_box_releases_a_floating_directive_where_it_was_written() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/book-sample.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let case = cases.iter().find(|c| c["key"] == "figure cited in a divided box bottom 50").unwrap();
    let (lead, rest) = case["markdown"].as_str().unwrap().split_once(":::callout").unwrap();
    let (body, tail) = rest.split_once("\n:::").unwrap();
    let (attrs, rest) = body.split_once('\n').unwrap();
    let (left, right) = rest.split_once("\n\nVea la :ref{id=\"a\"}.").unwrap();
    let repeat = |part: &str| [part.trim(); 3].join("\n\n");
    let source = format!(
        "{lead}:::callout{attrs}\nPrimera.\n\n{}\n\n::resource{{id=\"a\"}}\n\nÚltima.\n\n{}\n:::{tail}",
        repeat(left),
        repeat(right)
    );
    let mut cfg = case["config"].clone();
    cfg["layout"]["layoutType"] = json!("single");
    let mut resources = case["resources"].clone();
    for position in ["top", "bottom", "auto", "default"] {
        if position == "default" {
            resources[0].as_object_mut().unwrap().remove("placement");
        } else {
            resources[0]["placement"] = json!({"position":position});
        }
        let tree = compose(&source, cfg.clone(), resources.clone()).document_tree();
        let pages = tree["pages"].as_array().unwrap();
        assert_eq!(pages.len(), 4, "{position}");
        let pictures: Vec<_> = pages
            .iter()
            .enumerate()
            .flat_map(|(i, page)| {
                page["floats"].as_array().into_iter().flatten().filter(|f| f["type"] == "resource").map(move |_| i)
            })
            .collect();
        assert_eq!(pictures, [1], "{position}");
        for (page, blocks) in [17, 0, 14, 1].into_iter().enumerate() {
            let placed = pages[page]["columns"][0]["blocks"].as_array().unwrap();
            assert_eq!(placed.len(), blocks, "{position}, page {page}");
            assert!(placed.iter().all(|b| b["type"] != "resource"));
        }
    }

    // An inline copy stays inside the box even with a page-wide float style.
    cfg["layout"]["layoutType"] = json!("double");
    resources[0]["placement"] = json!({"position":"here","span":"page"});
    let tree = compose(&source, cfg, resources).document_tree();
    let mut found = 0;
    for page in tree["pages"].as_array().unwrap() {
        for column in page["columns"].as_array().unwrap() {
            let blocks = column["blocks"].as_array().unwrap();
            for picture in blocks.iter().filter(|v| v["type"] == "resource") {
                let owner = blocks
                    .iter()
                    .find(|b| b["type"] == "callout" && b["containerId"] == picture["containerId"])
                    .unwrap();
                let width = |b: &Value| b["bbox"]["width"].as_f64().unwrap();
                assert!((width(picture) + 24. - width(owner)).abs() < 1e-6);
                found += 1;
            }
        }
    }
    assert_eq!(found, 1);
}

/// Changes one setting of a config, named by its path.
fn set(config: &mut Value, path: &str, value: Value) {
    let slot = path.split('.').fold(config, |at, key| match (key.parse::<usize>(), at.is_array()) {
        (Ok(i), true) => &mut at[i],
        _ => {
            // A setting inside a word, such as the `fill` of a size, takes its place.
            if !at.is_object() {
                *at = json!({});
            }
            &mut at[key]
        }
    });
    *slot = value;
}

/// Each case changes one setting of a book, and has what its tree in 1.x
/// says of it: values by their path, `#` for the length of a list and null
/// for what is not there.
#[test]
fn each_setting_changes_the_document_tree_as_in_1x() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/settings-sample.json")).unwrap();
    let sample: Value = serde_json::from_str(&text).unwrap();
    let cases = sample["cases"].as_array().unwrap();
    let check = |case: &Value| {
        let key = case["key"].as_str().unwrap();
        let (book, change) = key.split_once(' ').unwrap();
        let (path, value) = change.split_once('=').unwrap();
        let book = &sample["books"][book];
        let mut config = book["config"].clone();
        set(&mut config, path, serde_json::from_str(value).unwrap());
        let tree = compose(book["markdown"].as_str().unwrap(), config, book["resources"].clone()).document_tree();
        case["tree"].as_object().unwrap().iter().find_map(|(path, old)| {
            let new = match path.strip_suffix("/#") {
                Some(list) => json!(tree.pointer(&format!("/{list}")).and_then(Value::as_array).map(Vec::len)),
                None => tree.pointer(&format!("/{path}")).cloned().unwrap_or_default(),
            };
            // The quotation now has the 1.5 em word spacing of the
            // surrounding text (#2744). Keep the original three lines in
            // the capture and check the new five against their source.
            if key == r#"L bodyText.wordSpacing={"value": 1.5, "unit": "em"}"#
                && let Some(field) = path.strip_prefix("pages/0/columns/1/blocks/")
            {
                let change = match field {
                    "#" => Some((json!(14), json!(13))),
                    "8/bbox/y" | "8/lines/0/bbox/y" => Some((json!(443.591), json!(459.591))),
                    "8/bbox/height" => Some((json!(48), json!(80))),
                    "8/lines/#" => Some((json!(3), json!(5))),
                    "8/lines/0/text" => {
                        let block = &tree["pages"][0]["columns"][1]["blocks"][8];
                        assert_eq!(block["type"], "blockquote");
                        let quote =
                            book["markdown"].as_str().unwrap().lines().find_map(|s| s.strip_prefix("> ")).unwrap();
                        let lines = block["lines"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|l| l["text"].as_str().unwrap())
                            .collect::<Vec<_>>();
                        assert_eq!(lines.join(" "), quote);
                        Some((
                            json!("libro reparte el texto en columnas de la misma altura y pone"),
                            json!("libro reparte el texto en columnas de"),
                        ))
                    }
                    "8/lines/0/baseline" => Some((json!(456.391), json!(472.391))),
                    "8/lines/0/plainEnd" => Some((json!(60), json!(37))),
                    _ => None,
                };
                if let Some((before, expected)) = change {
                    assert_eq!(old, &before);
                    return differs(&format!("{key} {path}"), &expected, &new);
                }
            }
            if key == r#"L codeStyle.span="page""#
                && let Some(field) = path.strip_prefix("pages/1/columns/4/blocks/")
            {
                // In the open columns this exercise was the last box.
                // The closing cut puts the contents after it (#2750).
                let recorded = match field {
                    "1/bbox/y" | "1/designOverlay/bbox/y" | "2/lines/0/bbox/y" => Some(347.591),
                    "2/lines/0/baseline" => Some(360.391),
                    "3/bulletY" => Some(389.191),
                    _ => None,
                };
                if let Some(y) = recorded {
                    assert_eq!(old, y);
                    let blocks = &tree["pages"][1]["columns"][4]["blocks"];
                    assert_eq!(blocks[1]["type"], "callout");
                    assert_eq!(blocks[5]["sourceStart"], 4741);
                    assert!(blocks[5].get("containerId").is_none());
                    return differs(&format!("{key} {path}"), &json!(y - 16. / 3.), &new);
                }
            }
            differs(&format!("{key} {path}"), old, &new)
        })
    };
    let bad: Vec<_> = std::thread::scope(|s| {
        let runs = cases.chunks(cases.len().div_ceil(8)).map(|part| {
            let check = &check;
            s.spawn(move || part.iter().filter_map(check).collect::<Vec<_>>())
        });
        let runs: Vec<_> = runs.collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    assert!(cases.len() >= 140 && bad.is_empty(), "{}", bad.join("\n"));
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

#[test]
fn css_hosts_can_resolve_a_missing_face_late_and_keep_declared_fallbacks() {
    let mut engine = engine();
    let make = |engine: &Engine, extra: Value| {
        let config = json!({"bodyText":{"fontFamily":"Late Family","fallbackFonts":extra},
            "characterStyles":[{"id":"key","fontFamily":"Georgia","fontSize":{"value":14,"unit":"pt"}}],
            "footer":{"elements":[{"kind":"text","id":"n","content":"Late {pageNumber}","fontFamily":"Press Serif"}]}});
        let manifest = json!({"id":"tree","name":"Tree","version":2,"locale":"en","configVersion":CONFIG_VERSION,
            "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":[]});
        let chapter = Chapter::new("a.md", "A", "Some *slant* and **bold** :span[Alfama]{style=\"key\"}.");
        let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
        engine.compose(&doc).unwrap().document_tree()
    };
    let segment = |doc: &Value, word: &str| {
        doc["pages"][0]["columns"][0]["blocks"][0]["lines"][0]["segments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["text"] == word)
            .unwrap()
            .clone()
    };
    let standard = make(&engine, json!([]));
    assert!(segment(&standard, "Some")["fontString"].as_str().unwrap().contains("EB Garamond"));
    engine.set_font_matching(postext_engine::FontMatching::Css);
    let late = make(&engine, json!([]));
    let footer = |doc: &Value| doc["pages"][0]["footer"]["blocks"][0]["fontString"].as_str().unwrap().to_owned();
    assert!(!footer(&standard).contains("Press Serif"));
    assert!(footer(&late).contains("Press Serif"));
    let block = &late["pages"][0]["columns"][0]["blocks"][0];
    for key in ["fontString", "italicFontString", "boldFontString"] {
        assert!(block[key].as_str().unwrap().contains("Late Family"));
    }
    for word in ["Some", "slant", "bold"] {
        assert!(segment(&late, word).get("fontString").is_none());
    }
    assert_eq!(segment(&late, "slant")["italic"], true);
    assert_eq!(segment(&late, "bold")["bold"], true);
    assert!(segment(&late, "Alfama")["fontString"].as_str().unwrap().contains("Georgia"));
    assert!(!segment(&standard, "Alfama")["fontString"].as_str().unwrap().contains("Georgia"));
    let declared = make(&engine, json!(["Open Sans"]));
    assert!(segment(&declared, "Some")["fontString"].as_str().unwrap().contains("Open Sans"));
    assert!(segment(&declared, "Alfama")["fontString"].as_str().unwrap().contains("Open Sans"));
}

#[test]
fn template_keys_ignore_moved_addresses_but_observe_the_ink_in_each_frame() {
    let source = |one: &str, two: &str, side: &str| {
        format!(
            "::::page{{template=t}}\n{one}\n::::\n\n::::page{{template=t}}\n{two}\n\n:::frame{{slot=side}}\n{side}\n:::\n::::\n"
        )
    };
    let keys = |text: String, color: &str| {
        let config = json!({"pageTemplates":[{"id":"t","frames":[{"name":"main","flow":true},
            {"name":"side","width":{"value":40,"unit":"mm"},"placement":{"anchor":{"to":"container","edge":"top-right"}}}]}],
            "bodyText":{"color":color}});
        let doc = compose(&text, config, json!([])).document_tree();
        doc["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["composed"]["layoutKey"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let original = keys(source("One", "Two", "Aside"), "#333333");
    assert_eq!(original.len(), 2);
    let shifted = keys(source("A much longer opening 🌍.", "Two", "Aside"), "#333333");
    assert_ne!(original[0], shifted[0]);
    assert_eq!(original[1], shifted[1]);
    let side = keys(source("One", "Two", "Other"), "#333333");
    assert_eq!(original[0], side[0]);
    assert_ne!(original[1], side[1]);
    let coloured = keys(source("One", "Two", "Aside"), "#770000");
    assert_ne!(original[0], coloured[0]);
    assert_ne!(original[1], coloured[1]);
}

/// A page small enough for a paragraph to cross to the next one.
fn small() -> Value {
    json!({"locale":"en","page":{"sizePreset":"custom","width":{"value":8,"unit":"cm"},"height":{"value":6,"unit":"cm"}},
        "layout":{"layoutType":"single"}})
}

/// A figure placed from a citation shares its source block, but it
/// cannot share the id by which a reader collects a split paragraph.
#[test]
fn float_addresses_do_not_absorb_the_words_at_their_call() {
    let image = |id: &str| {
        json!({"id":id,"name":id,"kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,
        "bitmap":{"fileId":"sea.png","format":"png","width":1200,"height":800}})
    };
    let prose = "The river flows towards the sea. ".repeat(120);
    let text = format!("See :ref{{id=sea}} and :ref{{id=land}}. {prose}\n");
    let book = compose(&text, small(), json!([image("sea"), image("land")]));
    let tree = book.document_tree();
    let mut ids = std::collections::BTreeSet::new();
    let mut heads = std::collections::BTreeSet::new();
    let mut pictures = std::collections::BTreeSet::new();
    let mut pieces = 0;
    for page in tree["pages"].as_array().unwrap() {
        let flow = page["columns"].as_array().unwrap().iter().flat_map(|c| c["blocks"].as_array().unwrap());
        for b in flow.chain(page["floats"].as_array().into_iter().flatten()) {
            let id = b["id"].as_str().unwrap();
            assert!(ids.insert(id), "two different blocks are both {id}");
            if b["type"] == "paragraph" {
                let base = id.rsplit_once("-cont-").map_or(id, |(head, part)| {
                    assert!(part.parse::<usize>().is_ok(), "non-numeric continuation {part}");
                    head
                });
                heads.insert(base);
                pieces += 1;
            } else if b["type"] == "resource" {
                pictures.insert(b["resourceBlock"]["resource"]["id"].as_str().unwrap());
            }
        }
    }
    assert_eq!(pictures.into_iter().collect::<Vec<_>>(), ["land", "sea"]);
    assert!(pieces > 1);
    assert_eq!(heads.len(), 1);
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
    assert_eq!((&call["text"], &call["footnoteId"], &call["width"]), (&json!("1"), &json!("a"), &json!(0)));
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

#[test]
fn the_opener_preserves_inline_chips_only_in_rich_title_fields() {
    for rich in [true, false] {
        let config = json!({"layout":{"layoutType":"single"},
            "headings":{"balancing":{"enabled":false},"levels":[{"level":1,"span":"page",
                "breakBefore":{"enabled":true,"parity":"any"},
                "advancedDesign":{"enabled":true,"slot":{"elements":[{
                    "kind":"text","id":"title","content":"{titleText}","fontSize":{"unit":"pt","value":20},
                    "inlineMarks":rich,"placement":{"anchor":{"to":"container","edge":"top-left"},
                        "size":{"width":"fill","height":"auto"}}}]}}}]},
             "chipStyles":[{"id":"mark","background":{"model":"hex","hex":"#cc3300"},"borderWidth":{"value":0,"unit":"pt"}}]});
        let doc = compose("# :chip[///]{style=mark} Title\n\nText.", config, json!([]));
        let tree = doc.document_tree();
        let head = &tree["pages"][0]["openerBand"]["blocks"][0];
        let row = &head["lines"][0];
        if rich {
            let chip = &row["runs"][0]["chip"];
            assert_eq!(chip["background"], "#cc3300", "{head}");
            assert_eq!(chip["runs"][0]["text"], "///");
            assert!(row["text"].as_str().unwrap().ends_with(" Title"));
        } else {
            assert_eq!(row["text"], "Title");
            assert!(row.get("runs").is_none());
        }
    }
}

#[test]
fn the_running_head_preserves_both_logical_and_visual_order() {
    let title = "السلام عليكم Latin";
    let config = json!({"locale":"ar","direction":"rtl","layout":{"layoutType":"single"},
        "bodyText":{"fontFamily":"Amiri"},
        "header":{"elements":[{"kind":"text","id":"rh","content":"{chapterTitle}","fontFamily":"Amiri",
           "placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":"fill"}}}]}});
    let tree = compose(&format!("# {title}\n\nنص."), config, json!([])).document_tree();
    let head = &tree["pages"][0]["header"]["blocks"][0];
    assert_eq!(head["direction"], "rtl", "{head}");
    let line = &head["lines"][0];
    assert_eq!(line["text"], title);
    let runs = line["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2, "{line}");
    assert_eq!(runs[0]["text"], "السلام عليكم ");
    assert_eq!(runs[0]["rtl"], true);
    assert_eq!(runs[1]["text"], "Latin");
    assert!(runs[1].get("rtl").is_none());
    assert_eq!(line["order"], json!([1, 0]));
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

#[test]
fn a_tight_panel_makes_its_picture_and_its_text_smaller() {
    let pt = |n: f64| json!({"value":n,"unit":"pt"});
    let padding = json!({"top":pt(6.),"right":pt(6.),"bottom":pt(6.),"left":pt(6.)});
    let config = json!({"bodyText":{"fontFamily":"EB Garamond"},"layout":{"layoutType":"single"},
        "calloutStyles":[{"id":"card","backgroundEnabled":true,"padding":padding}]});
    let sea = json!([{"id":"sea","name":"sea","kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,
        "bitmap":{"fileId":"sea.png","format":"png","width":1200,"height":800}}]);
    let text = "Before.\n\n:::page{split=\"45 / *\"}\n::panel{text box=card}\n## A title\n\nThe storm came in from the \
                west before noon.\n\n- One item\n- Two items\n\n::resource{id=\"sea\"}\n\n> A quote.\n::panel\n:::\n";
    // The comic can be the last block of its chapter.
    for end in ["", "\nAfter.\n"] {
        let tree = compose(&format!("{text}{end}"), config.clone(), sea.clone()).document_tree();
        let comic = tree["pages"].as_array().unwrap().iter().find_map(|p| p.get("comic")).unwrap();
        let frame = &comic["frames"][0];
        // The least sizes of a frame, as in 1.x.
        assert_eq!((&frame["imageScale"], &frame["scale"]), (&json!(0.8), &json!(0.9)), "{frame}");
    }
}

/// Every label of the lines of a tree, in reading order.
fn chips(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(o) => {
            out.extend(o.get("chip").filter(|c| c["styleId"].is_string()).cloned());
            o.values().for_each(|v| chips(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| chips(v, out)),
        _ => (),
    }
}

#[test]
fn the_labels_of_an_exercise_follow_its_version_and_its_language() {
    let text = ":::exercise{bank}\nWrite the words.\n\n::bank[zorro]\n\n\
        One [[{春|chun}]] and one [[árbol]] and one [[mesa]].\n:::\n\n\
        :::exercise\nWhich one?\n\n- [ ] this\n- [x] that\n:::\n\n\
        :::exercise\nJoin them.\n\n- one -> a very long line of words that needs more than one row of the page to be set\n\
        - two -> second\n:::\n";
    let read = |version: &str| {
        let config = json!({"locale":"es",
            "colorPalette":[{"id":"main-color","name":"Main","value":{"hex":"#1f6f8b","model":"hex"}}],
            "exerciseStyles":[{"id":"exercise","bank":{"order":"alpha"},
                "options":{"marker":"box"},"match":{"look":"dots"}}],
            "conditions":{"axes":{"audience":{"values":["student","teacher"]}},
                "variants":{"student":{"audience":"student"},"teacher":{"audience":"teacher"}},"active":version}});
        let tree = compose(text, config, json!([])).document_tree();
        let mut out = vec![];
        chips(&tree["pages"], &mut out);
        (tree, out)
    };
    let named = |list: &[Value], name: &str| -> Vec<Value> {
        list.iter().filter(|c| c["styleId"] == format!("__postext-ex-exercise-{name}")).cloned().collect()
    };
    let words =
        |c: &Value| c["runs"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap()).collect::<String>();
    let (tree, student) = read("student");
    // The bank is in the order of the language.
    let bank: Vec<_> = named(&student, "word").iter().map(words).collect();
    assert_eq!(bank, ["árbol", "mesa", "zorro", "春"]);
    // The box to tick has the main colour of the book.
    assert_eq!(named(&student, "tick")[0]["borderColor"], "#1f6f8b");
    // A hidden answer keeps its reading over the box.
    let blank = &named(&student, "blank")[0];
    assert_eq!(
        (words(blank), &blank["blank"], &blank["readings"][0]["text"]),
        (String::new(), &json!(true), &json!("chun"))
    );
    assert!(blank["readings"][0]["dy"].as_f64().unwrap() < -blank["ascent"].as_f64().unwrap() / 2.);
    // The rows to join are where the page has them.
    let rows = &tree["exercises"][2]["grids"][0]["rowsPt"];
    let gap = |n: usize| rows[n].as_f64().unwrap();
    assert!(gap(1) - gap(0) > gap(0) - 0.01 && gap(0) > 0., "{rows}");
    // The version for the teacher shows the answers.
    let (_, teacher) = read("teacher");
    let answers: Vec<_> = named(&teacher, "blank-answer").iter().map(words).collect();
    assert_eq!(answers, ["春", "árbol", "mesa"]);
    assert_eq!(named(&teacher, "blank-answer")[0]["readings"][0]["text"], "chun");
}

#[test]
fn a_label_tells_its_colour_its_field_and_the_places_of_its_words() {
    let config = json!({"locale":"en","chipStyles":[{"id":"key","color":{"hex":"#112233","model":"hex"},"bold":true}],
        "codeStyle":{"fontFamily":"Open Sans","inline":{"background":{"hex":"#eeeeee","model":"hex"}}}});
    let text = "**Set :chip[a  b]{style=key} here** and :chip[ ]{style=key field=total calc=\"sum(a, 2)\"} \
        with :swatch{color=\"#aa0000\"} and :swatch{color=\"#aa0000\" size=\"10pt\"}, **run `x` now**.\n";
    let tree = compose(text, config, json!([])).document_tree();
    let line = &tree["pages"][0]["columns"][0]["blocks"][0]["lines"];
    let parts: Vec<_> = line.as_array().unwrap().iter().flat_map(|l| l["segments"].as_array().unwrap()).collect();
    let mut labels = vec![];
    chips(line, &mut labels);
    assert_eq!((&labels[0]["color"], &labels[0]["sourceOffsets"]), (&json!("#112233"), &json!([6, 7, 9])));
    let field = &labels[1]["field"];
    assert_eq!((&field["name"], &field["kind"], &field["readonly"]), (&json!("total"), &json!("number"), &json!(true)));
    assert_eq!(field["calc"], json!({"op":"sum","args":["a", 2],"fields":["a"]}));
    let samples: Vec<_> = parts.iter().filter(|s| s["kind"] == "swatch").map(|s| &s["swatch"]).collect();
    assert_eq!(samples[0], &json!({"color":"#aa0000"}));
    assert!(samples[1]["side"].is_number() && samples[1]["borderWidth"].is_null());
    let code = parts.iter().find(|s| s["chip"]["styleId"] == "__postext-code").unwrap();
    assert_eq!(code["bold"], true);
}

/// A design of a part ties its elements to each other and a text can
/// be set several times in its line.
#[test]
fn the_design_of_a_part_is_laid_out_as_any_other() {
    let px = |n: f64| json!({"value":n,"unit":"px"});
    let look = |id: &str, to: &str, edge: &str| {
        json!({"id":id,"kind":"text","content":"ab","fontFamily":"EB Garamond","fontSize":px(20.),"color":{"hex":"#102030","model":"hex"},
            "placement":{"anchor":{"to":to,"edge":edge},"offset":{"x":px(10.),"y":px(5.)}}})
    };
    let mut copies = look("copies", "container", "bottom-left");
    copies["repeat"] = json!({"gap":px(8.),"count":3});
    copies["placement"]["offset"]["y"] = px(-40.);
    let config = json!({"locale":"en","parts":{"design":{"elements":[
        {"id":"band","kind":"box","style":{"backgroundColor":{"hex":"#ddeeff","model":"hex"}},
            "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(50.),"y":px(60.)},
                "size":{"width":px(200.),"height":px(80.)}}},
        look("name", "#band", "top-left"), copies]}}});
    let tree = compose(":::part{number=1 title=\"Water\"}\n:::\n\nWords.\n", config, json!([])).document_tree();
    let page = tree["pages"].as_array().unwrap().iter().find(|p| p["openerBand"].is_object()).unwrap();
    let blocks = page["openerBand"]["blocks"].as_array().unwrap();
    let named = |id: &str| blocks.iter().find(|b| b["elementId"] == id).unwrap_or_else(|| panic!("{id} in {blocks:?}"));
    let at = |b: &Value, key: &str| b["bbox"][key].as_f64().unwrap();
    let (band, name) = (named("band"), named("name"));
    assert_eq!((at(name, "x") - at(band, "x"), at(name, "y") - at(band, "y")), (10., 5.));
    let line = |id: &str| &named(id)["lines"][0];
    let width = |id: &str| line(id)["width"].as_f64().unwrap();
    assert_eq!(line("copies")["text"], "ab ab ab");
    assert!((width("copies") - 3. * width("name") - 16.).abs() < 0.01);
}

/// The room between two scripts is set. When the spaces of a line are fitted
/// to its measure, it keeps its own width.
#[test]
fn a_line_of_two_scripts_keeps_the_room_between_them() {
    let config = json!({"locale":"ja","page":{"sizePreset":"custom","width":{"value":12,"unit":"cm"},"height":{"value":20,"unit":"cm"}},
        "layout":{"layoutType":"single"},"bodyText":{"textAlign":"justify"}});
    let words = |n: usize| format!("{}は12 kmとOpen Sansで組む。", "値".repeat(1 + n % 7));
    let text: String = (0..60).map(words).collect();
    let tree = compose(&text, config, json!([])).document_tree();
    let mut seen = 0;
    for line in tree["pages"][0]["columns"][0]["blocks"][0]["lines"].as_array().unwrap() {
        let segments = line["segments"].as_array().unwrap();
        let rooms = |own: bool| {
            let all = segments.iter().filter(move |s| s["kind"] == "space" && (s["autospace"] == true) == own);
            all.map(|s| s["width"].as_f64().unwrap()).collect::<Vec<_>>()
        };
        let (between, words) = (rooms(true), rooms(false));
        let fitted = line["isLastLine"] != true;
        if let (Some(room), Some(space), true) = (between.first(), words.first(), fitted) {
            assert!((room - space).abs() > 0.05, "{}: {between:?} {words:?}", line["text"]);
            seen += 1;
        }
    }
    assert!(seen > 10, "{seen}");
}

#[test]
fn picture_descriptions_in_table_cells_belong_to_the_resource_even_when_the_file_is_shared() {
    let image = |id: &str| {
        json!({"id":id,"kind":"bitmap","typeId":"figure",
            "bitmap":{"fileId":"coast.png","format":"png","width":120,"height":80}})
    };
    let mut label = image("one");
    label["caption"] = json!("Coast");
    let mut described = image("two");
    described["altText"] = json!("Dawn over the bay");
    let mut decorative = image("three");
    decorative["altText"] = json!("Repeated");
    decorative["decorative"] = json!(true);
    let cell = |id: &str| json!({"content":"","image":{"resourceId":id}});
    let table = json!({"id":"t","kind":"table","typeId":"table","table":{"model":{"rows":[
        [{"content":"A","isHeader":true},{"content":"B","isHeader":true},{"content":"C","isHeader":true}],
        [cell("one"),cell("two"),cell("three")]]}}});
    let tree = compose("::resource{id=\"t\"}", json!({}), json!([table, label, described, decorative])).document_tree();
    let blocks = tree["pages"].as_array().unwrap().iter().flat_map(|p| {
        let columns = p["columns"].as_array().unwrap().iter().flat_map(|c| c["blocks"].as_array().unwrap());
        columns.chain(p["floats"].as_array().into_iter().flatten())
    });
    let photos: Vec<_> = blocks
        .flat_map(|b| b["resourceBlock"]["table"]["cells"].as_array().into_iter().flatten())
        .filter_map(|cell| cell.get("image"))
        .collect();
    assert_eq!(photos.len(), 3);
    assert_eq!(photos[0]["altText"], "Coast");
    assert_eq!(photos[0]["altIsLabel"], true);
    assert_eq!(photos[1]["altText"], "Dawn over the bay");
    assert!(photos[1].get("altIsLabel").is_none());
    assert!(photos[2].get("altText").is_none() || photos[2]["altIsLabel"] == true);
}

/// Its end passes the other edge, as in 1.x.
#[test]
fn a_formula_wider_than_its_cell_starts_at_the_edge() {
    let row = |align: &str| {
        let formula = "$a+b+c+d+e+f+g+h+i+j$";
        json!([{"content":"A long name"},{"content":"for this row"},{"content":formula,"align":align}])
    };
    let resource =
        json!({"id":"t","kind":"table","typeId":"table","table":{"model":{"rows":[row("right"), row("center")]}}});
    let book = compose("Before.\n\n::resource{id=\"t\"}\n", small(), json!([resource]));
    let tree = book.document_tree();
    let mut seen = 0;
    let blocks = tree["pages"].as_array().unwrap().iter().flat_map(|p| {
        let columns = p["columns"].as_array().unwrap().iter().flat_map(|c| c["blocks"].as_array().unwrap());
        columns.chain(p["floats"].as_array().into_iter().flatten())
    });
    for cell in blocks.flat_map(|b| b["resourceBlock"]["table"]["cells"].as_array().into_iter().flatten()) {
        for line in cell["lines"].as_array().unwrap() {
            let (bounds, held) = (&line["bbox"], &cell["rect"]);
            assert!(bounds["x"].as_f64() > held["x"].as_f64(), "{bounds} in {held}");
            seen += usize::from(bounds["width"].as_f64() > held["width"].as_f64());
        }
    }
    assert!(seen > 0);
}

#[test]
fn each_step_of_a_stepped_line_has_its_number() {
    let mut config = small();
    config["lineNumbers"] = json!({"enabled":true,"interval":1});
    let book = compose(":::verse\nOne\n+ two\n+ three\nFour\n:::\n", config, json!([]));
    let tree = book.document_tree();
    let numbers = tree["pages"][0]["lineNumbers"]["blocks"].as_array().unwrap();
    let numbers: Vec<_> = numbers.iter().map(|n| &n["lines"][0]["text"]).collect();
    assert_eq!(numbers, ["1", "2", "3", "4"]);
}

#[test]
fn a_stepped_line_that_opens_a_stanza_starts_where_the_last_one_ended() {
    let tree = compose(":::verse\nOne\n+ two\n\n+ three\nFour\n:::\n", small(), json!([])).document_tree();
    let list = |v: &Value, key: &str| v[key].as_array().unwrap().clone();
    let indents: Vec<_> = list(&tree, "pages")
        .iter()
        .flat_map(|p| list(p, "columns"))
        .flat_map(|c| list(&c, "blocks"))
        .flat_map(|b| list(&b, "lines"))
        .map(|l| l["verseLine"]["indent"].as_f64().unwrap_or(0.))
        .collect();
    assert_eq!(indents.len(), 4);
    assert!(indents[0] == 0. && indents[1] > 0. && indents[2] > indents[1] && indents[3] == 0., "{indents:?}");
}

#[test]
fn a_section_can_have_its_own_line_between_columns() {
    let mut config = small();
    config["headingStyles"] = json!([{"id":"news","name":"News","layout":{"layoutType":"double",
        "columnRule":{"enabled":true,"color":{"hex":"#ff0000"},"lineWidth":{"value":2,"unit":"pt"}}}}]);
    let text = "# News {style=\"news\"}\n\n".to_owned() + &"Some words of the first story. ".repeat(12);
    let tree = compose(&text, config, json!([])).document_tree();
    let rule = &tree["pages"][0]["columnRule"];
    assert_eq!(rule["color"], "#ff0000", "{rule}");
}

#[test]
fn a_tree_brought_up_to_date_has_only_the_pages_that_an_edit_reached() {
    let text = "One page.\n\n:::pagebreak\n\nAnother page.\n\n:::pagebreak\n\nThe last page.";
    let manifest = json!({"id":"tree","name":"Tree","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"config":{},"resources":[]});
    let chapter = Chapter::new("a.md", "A", text);
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    let engine = engine();
    let mut session = engine.session(doc).unwrap();
    let first = session.compose().unwrap();
    let (old, mut held) = (first.document_tree(), HeldTree::new(&first));
    let at = text.find("Another").unwrap();
    held.edited(&session.edit(Edit::new(&first, 0, at..at + 7, "A second")).unwrap());
    let now = session.snapshot().unwrap().clone();
    let (changes, whole) = (held.update(&now), now.document_tree());
    assert_eq!(held.revision(), now.revision());
    assert_eq!(changes["moves"], json!([{"at":at + 7,"delta":1}]));
    assert_eq!((&changes["pages"][0], &changes["pages"][2]), (&json!(0), &json!(2)));
    assert_eq!(changes["pages"][1], whole["pages"][1]);
    let start = |tree: &Value| tree["pages"][2]["columns"][0]["blocks"][0]["sourceStart"].as_u64().unwrap();
    assert_eq!(start(&old) + 1, start(&whole));
    // Another block changes the places of all that follow: the whole tree.
    held.edited(&session.edit(Edit::new(&now, 0, 0..0, "New.\n\n")).unwrap());
    let now = session.snapshot().unwrap();
    assert_eq!(held.update(now), now.document_tree());
}

#[test]
fn nested_boxes_link_only_their_own_printed_descendants() {
    let text = "First.\n\n:::callout{type=\"note\"}\nA child.\n\n:::callout{type=\"note\"}\nA nested paragraph.\n:::\n\nFinal one.\n:::\n\nOther.";
    let tree = compose(text, json!({}), json!([])).document_tree();
    let blocks: Vec<_> = tree["pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["columns"].as_array().unwrap())
        .flat_map(|c| c["blocks"].as_array().unwrap())
        .collect();
    let order = blocks.iter().map(|b| (&b["type"], &b["sourceStart"])).collect::<Vec<_>>();
    assert_eq!(order.len(), 7, "{order:?}");
    for (at, descendants) in [(1, 2..6), (3, 4..5)] {
        let frame = &blocks[at];
        let box_data = &frame["callout"];
        assert_eq!(box_data["span"], "column");
        assert_eq!(box_data["placement"], "here");
        let ids = blocks[descendants].iter().map(|b| &b["id"]).collect::<Vec<_>>();
        assert_eq!(box_data["childIds"], json!(ids));
        let inner = &box_data["innerRect"];
        for axis in ["x", "y"] {
            let origin = frame["bbox"][axis].as_f64().unwrap() + inner[axis].as_f64().unwrap();
            assert!((origin - blocks[at + 1]["bbox"][axis].as_f64().unwrap()).abs() < 0.01);
        }
    }
}

#[test]
fn a_split_callout_links_the_text_of_each_column_separately() {
    let text = format!(":::callout{{type=\"note\"}}\n{}\n:::", "Inside.\n\n".repeat(90));
    let tree = compose(&text, json!({}), json!([])).document_tree();
    let mut parts = 0;
    for page in tree["pages"].as_array().unwrap() {
        for column in page["columns"].as_array().unwrap() {
            let blocks = column["blocks"].as_array().unwrap();
            if let Some((frame, content)) = blocks.split_first() {
                let expected = content.iter().map(|b| &b["id"]).collect::<Vec<_>>();
                assert_eq!(frame["callout"]["childIds"], json!(expected));
                parts += 1;
            }
        }
    }
    assert!(parts > 1);
}

/// Both halves of a spread tell the text of a frame that crosses the fold.
/// An edit further down that paragraph changes the two of them.
#[test]
fn both_halves_of_a_spread_are_brought_up_to_date() {
    let lines: Vec<_> = (1..13).map(|n| format!("Line {n}")).collect();
    let text = format!("::::page{{template=p spread}}\n:::frame{{slot=body}}\n{}\n:::\n::::", lines.join("  \n"));
    let px = |v: f64| json!({"value":v,"unit":"px"});
    let frame = |x: f64, width: f64, more: Value| {
        let mut frame = json!({"name":"body","width":px(width),"height":px(126.),
            "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(146.)}}});
        frame.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        frame
    };
    let mut config = small();
    config["page"] = json!({"width":px(1000.),"height":px(1400.)});
    config["bodyText"] = json!({"fontFamily":"EB Garamond","fontSize":px(32.),"lineHeight":px(42.)});
    let across = json!({"crossGutter":true,"overflow":{"continueIn":"template:q","mark":false}});
    config["pageTemplates"] = json!([
        {"id":"p","spread":true,"area":"trim","frames":[frame(689., 622., across)]},
        {"id":"q","area":"trim","frames":[frame(112., 570., json!({}))]}]);
    let manifest = json!({"id":"tree","name":"Tree","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":[]});
    let chapter = Chapter::new("a.md", "A", text.as_str());
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    let engine = engine();
    let mut session = engine.session(doc).unwrap();
    let first = session.compose().unwrap();
    let mut held = HeldTree::new(&first);
    let at = text.find("Line 9").unwrap();
    held.edited(&session.edit(Edit::new(&first, 0, at..at + 4, "The line")).unwrap());
    let now = session.snapshot().unwrap().clone();
    let (changes, whole) = (held.update(&now), now.document_tree());
    let mut halves = 0;
    for (new, page) in changes["pages"].as_array().unwrap().iter().zip(whole["pages"].as_array().unwrap()) {
        if let Some(blocks) = page["composed"]["frames"][0]["facingBlocks"].as_array() {
            halves += 1;
            let (frame, children) = blocks.split_first().unwrap();
            let ids = children.iter().map(|b| b["id"].as_str().unwrap()).collect::<Vec<_>>();
            assert!(!ids.is_empty() && ids.iter().all(|id| id.ends_with("-facing")));
            assert_eq!(frame["callout"]["childIds"], json!(ids));
            assert_eq!(new, page);
        }
    }
    assert_eq!(halves, 1);
}

/// The number of a code line has no place in its text. On a mirrored page
/// its pieces come first, in the order of 1.x.
#[test]
fn the_number_of_a_code_line_comes_first_on_a_mirrored_page() {
    let book = compose(
        "```js\nf() // <1>\n```\n1. One.",
        json!({"direction":"rtl","codeStyle":{"callouts":{"enabled":true}}}),
        json!([]),
    );
    let tree = book.document_tree();
    let blocks = tree["pages"][0]["columns"][0]["blocks"].as_array().unwrap();
    let line = blocks.iter().flat_map(|b| b["lines"].as_array().into_iter().flatten()).find(|l| l["text"] == "f()");
    let line = line.unwrap_or_else(|| panic!("{blocks:?}"));
    assert_eq!(line["segments"].as_array().unwrap().len(), 4, "{line}");
    assert_eq!(line["order"], json!([3, 2, 1, 0]));
}

#[test]
fn heading_breaks_count_utf16_units_before_design_brackets_and_numbering() {
    let c = json!({"locale":"zh-Hans","headings":{"levels":[{"level":1,"numberingTemplate":"I","textTransform":"uppercase"}]}});
    let tree = compose(r"# A𠀀 \\ 2026年:book[红楼梦] \\ Annual meeting", c, json!([])).document_tree();
    let b = &tree["pages"][0]["columns"][0]["blocks"][0];
    assert_eq!(b["titleBreaks"], json!([3, 12]));
    assert_eq!(b["titleLength"], "A𠀀 2026年红楼梦 Annual meeting".encode_utf16().count());
    assert_eq!(b["sourceTitle"], "A𠀀2026年《红楼梦》Annual meeting");
}

#[test]
fn print_masters_travel_with_design_and_table_images() {
    let picture = json!({"id":"fig","kind":"svg","typeId":"figure",
        "caption":"A *dream* of :chip[red]     figures :ref{id=f text=\"above\"} $x$.",
        "svg":{"fileId":"fig.svg","width":120,"height":80,"pdfFileId":"fig.pdf"}});
    let table = json!({"id":"t","kind":"table","typeId":"table","table":{"model":{"rows":[
        [{"content":"Cell","image":{"resourceId":"fig"}}]]}},"placement":{"position":"here"}});
    let c = json!({"header":{"elements":[{"kind":"image","id":"logo","resourceId":"fig","placement":{
        "anchor":{"to":"container","edge":"top-left"},"size":{"width":{"value":40,"unit":"pt"}}}}]}});
    let tree = compose("Text.\n\n::resource{id=\"t\"}", c, json!([picture, table])).document_tree();
    let page = &tree["pages"][0];
    let design = page["header"]["blocks"].as_array().unwrap().iter().find(|b| b["kind"] == "image").unwrap();
    let cell = page["columns"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| c["blocks"].as_array().unwrap())
        .chain(page["floats"].as_array().into_iter().flatten())
        .find_map(|b| b["resourceBlock"]["table"]["cells"][0].get("image"))
        .unwrap();
    assert_eq!(design.get("altText"), None, "A repeated running head remains a pagination artifact");
    assert_eq!(design.get("altIsLabel"), None);
    for image in [cell, design] {
        assert_eq!(image["fileId"], "fig.svg");
        assert_eq!(image["pdfFileId"], "fig.pdf");
    }
}

#[test]
fn small_caps_reference_keeps_its_label_runs_and_their_target() {
    let source = "See :smallcaps[the :ref{id=f1}] now.\n\n::resource{id=\"f1\"}";
    let figure = json!({"id":"f1","typeId":"figure","kind":"bitmap", "caption":"A square.",
        "altText":"A red square on white", "bitmap":{"fileId":"f1.png","width":400,"height":300,"format":"png"}});
    let book = compose(source, json!({"locale":"en-us"}), json!([figure]));
    let tree = book.document_tree();
    let mut runs = Vec::new();
    for segment in tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0]["segments"].as_array().unwrap() {
        if segment["refResourceId"] == "f1" {
            runs.push(&segment["text"]);
        }
    }
    assert_eq!(json!(runs), json!(["F", "IG", ".\u{a0}1"]));
}

#[test]
fn chip_rules_use_the_baseline_of_their_own_label() {
    let source = "A :chip[~~Service fee~~] and :chip[the ~~tax~~]";
    let tree = compose(source, json!({}), json!([])).document_tree();
    let parts = tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0]["segments"].as_array().unwrap();
    let rules = parts.iter().filter_map(|s| s.get("chip").map(|c| &c["strikes"][0])).collect::<Vec<_>>();
    assert_eq!(rules.len(), 2);
    for rule in &rules {
        assert!(rule["thickness"].as_f64().is_some_and(|n| n > 0.), "{rule}");
        assert!(rule["length"].as_f64().unwrap() > 0.);
    }
    assert!(rules[0]["y"].as_f64().unwrap() < 0.);
    assert_eq!(rules[1]["y"], rules[0]["y"]);
    assert_eq!(rules[0]["x"], 0.);
    assert!(rules[1]["x"].as_f64().unwrap() > 0.);
}

#[test]
fn an_arabic_vowel_keeps_its_own_marks_and_the_base_letters_position() {
    let source = "كتاب**َ** بيت";
    let config = json!({"locale":"ar","bodyText":{"fontFamily":"Amiri","boldColor":{"hex":"#c00000","model":"hex"}}});
    let book = compose(source, config.clone(), json!([]));
    let plain = compose("كتابَ بيت", config.clone(), json!([]));
    let tree = book.document_tree();
    let other = plain.document_tree();
    let first = |t: &Value| t["pages"][0]["columns"][0]["blocks"][0]["lines"][0]["segments"][0].clone();
    let word = first(&tree);
    assert_eq!(word["text"], "كتابَ");
    assert!((word["width"].as_f64().unwrap() - first(&other)["width"].as_f64().unwrap()).abs() < 1e-10);
    assert_eq!(word["runs"], json!([{"text":"كتاب"},{"text":"َ","bold":true}]));
    let mixed = compose("**كت**اب**َ** بيت", config, json!([])).document_tree();
    assert_eq!(first(&mixed)["runs"], json!([{"text":"كت","bold":true},{"text":"اب"},{"text":"َ","bold":true}]));
}

#[test]
fn the_opener_maps_a_reference_expanded_inside_an_edited_title() {
    let source = "# The **new** edition of :ref{id=\"chap\" text=\"the book\"} today\n\nSecond.\n\n## Chapter {#chap}";
    let config = json!({"layout":{"layoutType":"single"},"headings":{"balancing":{"enabled":false},"levels":[{"level":1,"span":"page","breakBefore":{"enabled":true,"parity":"any"},
        "advancedDesign":{"enabled":true,"slot":{"elements":[{
            "kind":"text","id":"title","content":"{titleText}","fontSize":{"unit":"pt","value":20},
            "inlineMarks":true,"placement":{"anchor":{"to":"container","edge":"top-left"},
                "size":{"width":"fill","height":"auto"}}}]}}}]}});
    let view = compose(source, config, json!([]));
    let tree = view.document_tree();
    let page = tree["pages"].as_array().unwrap().iter().find(|p| p["openerBand"].is_object()).unwrap();
    let title = &page["openerBand"]["blocks"][0];
    let expected = "The new edition of the book today";
    assert_eq!(title["sourceText"], expected);
    let source_map = title["sourceMap"].as_array().unwrap();
    assert_eq!(source_map.len(), expected.len());
    for word in ["The", "new", "edition", "today"] {
        assert_eq!(source_map[expected.find(word).unwrap()], source.find(word).unwrap(), "{word}");
    }
}

#[test]
fn fit_history_only_reports_images_that_the_frame_can_resize() {
    // #2755. All three overrun the frame. Only the free figure can shrink.
    let mm = |value| json!({"unit":"mm","value":value});
    let config = json!({
        "page":{"sizePreset":"custom","width":mm(120),"height":mm(120),
            "margins":{"top":mm(12),"right":mm(12),"bottom":mm(12),"left":mm(12)}},
        "layout":{"layoutType":"single"},
        "calloutStyles":[{"id":"note"}],
        "pageTemplates":[{"id":"p","frames":[{"name":"b","flow":true,"height":mm(22)}]}]
    });
    let image = json!({"id":"pic","typeId":"figure","kind":"svg","placement":{"position":"here"},
        "svg":{"fileId":"pic.svg","width":400,"height":200}});
    let table = json!({"id":"pic","typeId":"table","kind":"table","placement":{"position":"here"},
    "table":{"model":{"headerRowCount":1,"rows":[
        [{"content":"Month"},{"content":"Depth of the water"}],
        [{"content":"March"},{"content":"Two metres and a half"}],
        [{"content":"April"},{"content":"Three metres"}],
        [{"content":"May"},{"content":"Two metres"}]
    ]}}});
    let picture = "::resource{id=\"pic\"}";
    let boxed = format!(":::callout{{type=note}}\n{picture}\n:::");
    for (resource, body, scaled) in [(&image, picture, true), (&image, boxed.as_str(), false), (&table, picture, false)]
    {
        let text = format!(
            "::::page{{template=p}}\nThe river comes down from the hills and turns past the old mill \
            before it reaches the town.\n\n{body}\n::::"
        );
        let v = compose(&text, config.clone(), json!([resource]));
        let tree = v.document_tree();
        let page = &tree["pages"][0]["composed"];
        let factor = page["frames"][0].get("imageScale").and_then(Value::as_f64);
        assert_eq!(factor, scaled.then_some(0.8), "{body}");
        let log = page["log"].as_array().unwrap();
        assert_eq!(log.iter().any(|e| e["kind"] == "imageScaled"), scaled, "{log:?}");
        let notice = tree["contentWarnings"].as_array().unwrap().iter().find(|w| w["kind"] == "frameOverflow").unwrap();
        let steps = notice["stepsTried"].as_array().unwrap();
        assert_eq!(steps.iter().any(|s| s == "scaleImages"), scaled, "{body} {} {steps:?}", resource["kind"]);
    }
}
