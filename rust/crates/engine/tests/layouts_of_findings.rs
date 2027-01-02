//! What 1.x reports of the pages of some small books, with all its values.
//! See `stored` in `migration/findings/replay.mjs`.
use postext_engine::{CONFIG_VERSION, Chapter, Document, Engine, FontDescriptor, OpenOptions};
use serde_json::{Map, Value, json};

const LAYOUTS: &str = include_str!("../../../migration/findings/layouts.json");

macro_rules! face {
    ($name:literal) => {
        include_bytes!(concat!("../../../../packages/postext-cli/fonts/", $name, ".ttf")).as_slice()
    };
}

/// The faces of the command-line package.
fn engine() -> Engine {
    let mut engine = Engine::new();
    let mut add = |family, weight, italic, bytes: &[u8]| {
        engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes.to_vec()).unwrap();
    };
    add("EB Garamond", 400, false, face!("EBGaramond-400"));
    add("EB Garamond", 400, true, face!("EBGaramond-400i"));
    add("EB Garamond", 700, false, face!("EBGaramond-700"));
    add("EB Garamond", 700, true, face!("EBGaramond-700i"));
    add("Open Sans", 400, false, face!("OpenSans-400"));
    add("Open Sans", 400, true, face!("OpenSans-400i"));
    add("Open Sans", 600, false, face!("OpenSans-600"));
    add("Open Sans", 700, false, face!("OpenSans-700"));
    add("Open Sans", 700, true, face!("OpenSans-700i"));
    engine
}

/// The faces that a book brings, which are read from the repository.
fn dressed(faces: &Value) -> Engine {
    let mut engine = engine();
    for face in faces.as_array().unwrap() {
        let path = format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), face["file"].as_str().unwrap());
        engine.register_font(face["family"].as_str().unwrap(), std::fs::read(path).unwrap()).unwrap();
    }
    engine
}

/// The reference recorder strips build-specific block IDs (replay.mjs).
/// Check the actual link on its reported page before comparing the rest.
fn has_block(v: &Value, id: &str) -> bool {
    match v {
        Value::Array(values) => values.iter().any(|e| has_block(e, id)),
        Value::Object(fields) => {
            (v["id"] == id && v["type"].is_string() && v["bbox"].is_object())
                || fields.values().any(|e| has_block(e, id))
        }
        _ => false,
    }
}

/// Lengths and shares to nine digits, whole numbers as integers.
fn rounded(value: &mut Value) {
    match value {
        Value::Number(n) if n.is_f64() => {
            let n = (n.as_f64().unwrap() * 1e9).round() / 1e9;
            *value = if n.fract() == 0. { json!(n as i64) } else { json!(n) };
        }
        Value::Array(list) => list.iter_mut().for_each(rounded),
        Value::Object(fields) => fields.values_mut().for_each(rounded),
        _ => (),
    }
}

/// A finding without what the engines tell in another way. Of a missing
/// character 1.x names as `supplier` a family of the same list, and here it
/// is the face that draws it.
fn plain(finding: &Value) -> Map<String, Value> {
    let mut finding = finding.clone();
    rounded(&mut finding);
    let mut out = finding.as_object().unwrap().clone();
    if out["kind"].as_str().unwrap().starts_with("glyphFallback") {
        out.retain(|key, _| !matches!(key.as_str(), "supplier" | "count"));
        let characters = out["characters"].as_array_mut().unwrap();
        characters.sort_by_key(ToString::to_string);
    }
    out
}

/// Equal, except for a place that 1.x does not tell, or tells as the start
/// of the text, and for the marks of Arabic, which 1.x measures word
/// by word in pixels.
fn same(own: &Map<String, Value>, told: &Map<String, Value>) -> bool {
    let untold = !told.contains_key("sourceStart") || told["sourceEnd"] == 0;
    let place = |key: &str| untold && matches!(key, "sourceStart" | "sourceEnd");
    let near = |key: &str, value: &Value| {
        let number = |v: Option<&Value>| v.and_then(Value::as_f64).unwrap_or(f64::NAN);
        key == "neededEm" && (number(own.get(key)) - number(Some(value))).abs() < 0.1
    };
    told.iter().all(|(key, value)| own.get(key) == Some(value) || place(key) || near(key, value))
        && own.keys().all(|key| told.contains_key(key) || place(key))
}

/// Decisions 593–594. Increasing the host height can restore a larger
/// picture. Pin both versions of each suggestion and try them on
/// independent copies of the original document.
fn check_heights(
    name: &str,
    engine: &Engine,
    doc: &Document,
    native: &mut Vec<Map<String, Value>>,
    old: &mut Vec<Map<String, Value>>,
) {
    let old_max = match name {
        "labelled frame that begins late" => 30,
        "labelled frame that goes on" => 29,
        _ => return,
    };
    let notice = |f: &Map<String, Value>| {
        f["kind"] == "frameOutsideArea" && f.get("frame").is_some_and(|frame| frame == "ahorro-fotos")
    };
    let i = old.iter().position(notice).unwrap();
    let mut expected = old.remove(i);
    let found = native.remove(i);
    assert!(notice(&found));
    for (n, kind, before, now) in [(0, "maxHeight", old_max, 30), (2, "minHeight", 32, 34)] {
        let proposal = &mut expected["proposals"][n];
        assert_eq!(proposal["kind"], kind);
        assert_eq!(proposal["value"], json!({"value":before,"unit":"mm"}));
        proposal["value"]["value"] = json!(now);
        let (frame, field) = proposal["path"].as_str().unwrap().rsplit_once('/').unwrap();
        assert_eq!(field, kind);
        for height in std::iter::once(now).chain((before != now).then_some(before)) {
            let mut config = doc.config().clone();
            config.pointer_mut(frame).unwrap()[field] = json!({"value":height,"unit":"mm"});
            let view = engine.compose(&doc.with_config(config).unwrap()).unwrap();
            let outside = view.findings().iter().any(|f| notice(f.details.as_object().unwrap()));
            // Only the old 32 mm minimum still leaves the picture outside.
            assert_eq!(outside, kind == "minHeight" && height == before, "{name} {kind} {height}");
        }
    }
    assert_eq!(found, expected, "{name}");
}

/// Decision 604. In the six narrow streams 1.x drew the first word
/// across the gutter. Verify each new division against its printed
/// line and its own address before comparing the remaining notices.
fn check_column_openings(view: &postext_engine::Snapshot, source: &str, native: &mut Vec<Map<String, Value>>) {
    let starts: Vec<_> = source.match_indices("Item ").map(|(i, _)| i).collect();
    assert_eq!(starts, [32, 129, 226, 323, 420, 517]);
    let mut breaks = vec![];
    for (page, sheet) in view.pages().enumerate() {
        let lines: Vec<_> = sheet.lines().map(|(_, line)| line.text()).collect();
        for pair in lines.windows(2).filter(|pair| pair[0] == "Ite-") {
            assert!(pair[1].starts_with('m'));
            breaks.push(page);
        }
    }
    assert_eq!(breaks, [0, 0, 0, 0, 0, 1]);
    for (start, page) in starts.into_iter().zip(breaks) {
        let expected = plain(&json!({"kind":"wordDividedByCharacter","text":"Ite-",
            "sourceStart":start,"sourceEnd":start+3,"pageIndex":page}));
        let i = native.iter().position(|f| f == &expected).unwrap();
        native.remove(i);
    }
}

#[test]
fn small_layouts_check_each_1_x_finding_and_the_corrected_height_advice() {
    let all: Value = serde_json::from_str(LAYOUTS).unwrap();
    let kinds: Vec<&str> = all["kinds"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
    let mut engine = engine();
    let mut seen = std::collections::BTreeSet::new();
    let mut wrong = vec![];
    for book in all["books"].as_array().unwrap() {
        let name = book["name"].as_str().unwrap();
        let locale = book["config"]["locale"].as_str().unwrap_or("en");
        let manifest = json!({"id":name,"name":name,"version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"title":"One","file":"1.md"}],"config":book["config"],
            "resources":book.get("resources").cloned().unwrap_or(json!([]))});
        let chapter = Chapter::new("1.md", "One", book["text"].as_str().unwrap());
        let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
        let mut own_faces = book.get("faces").map(dressed);
        let faces = own_faces.as_mut().unwrap_or(&mut engine);
        let view = faces.compose(&doc).unwrap();
        let pages = std::cell::OnceCell::new();
        let own = view.findings().into_iter().map(|f| {
            let mut item = f.details;
            if item["kind"] == "glyphFallbackAt" {
                let tree = pages.get_or_init(|| view.document_tree());
                let page = item["pageIndex"].as_u64().unwrap() as usize;
                let id = item["blockId"].as_str().unwrap();
                assert!(has_block(&tree["pages"][page], id), "{}: {item}", book["name"]);
                item.as_object_mut().unwrap().shift_remove("blockId");
            }
            item
        });
        let mut own: Vec<_> =
            own.filter(|f| f["kind"].as_str().is_some_and(|k| kinds.contains(&k))).map(|f| plain(&f)).collect();
        let mut missing: Vec<_> = book["findings"].as_array().unwrap().iter().map(plain).collect();
        if name == "columnsTooNarrow 2" {
            check_column_openings(&view, book["text"].as_str().unwrap(), &mut own);
        }
        // Loose lines of one page are told in the order of the text.
        let step = |f: &Map<String, Value>| match f["kind"].as_str() {
            Some(kind @ "raggedLine") => format!("{kind} {} {}", f["pageIndex"], f["sourceStart"]),
            _ => f["kind"].to_string(),
        };
        let order = |list: &[Map<String, Value>]| list.iter().map(step).collect::<Vec<_>>();
        let orders = [order(&own), order(&missing)];
        seen.extend(missing.iter().map(|f| f["kind"].as_str().unwrap().to_owned()));
        check_heights(name, faces, &doc, &mut own, &mut missing);
        missing.retain(|told| {
            let at = own.iter().position(|f| same(f, told));
            at.map(|at| own.swap_remove(at)).is_none()
        });
        if !own.is_empty() || !missing.is_empty() {
            let show = |list: Vec<Map<String, Value>>| {
                list.into_iter().map(|f| format!("\n    {}", Value::from(f))).collect::<String>()
            };
            wrong.push(format!("{name}\n  only native:{}\n  only 1.x:{}", show(own), show(missing)));
        } else if orders[0] != orders[1] {
            wrong.push(format!("{name}\n  order: {}\n  1.x: {}", orders[0].join(" "), orders[1].join(" ")));
        }
    }
    assert!(wrong.is_empty(), "{} books:\n{}", wrong.len(), wrong.join("\n\n"));
    assert!(kinds.iter().all(|k| seen.contains(*k)), "a kind without a book");
}
