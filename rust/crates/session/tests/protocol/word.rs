use super::{BINARY, Host, Value, call, err, json};

fn request(op: &str) -> Value {
    json!({"op":op,"format":"docx","word":{"chapters":[{"id":"desk/../one"}],
        "createdAt":"2026-03-08T10:12:34.125Z"},"metadata":{"modified":"2026-03-08T10:12:34Z"}})
}

#[test]
fn editable_review_is_addressable_before_layout_and_checks_its_identity() {
    let h = &mut Host::default();
    json(h, json!({"op":"open"}), b"One paragraph.\n\nTwo.");
    let key = request("wordMap");
    let result = json(h, key.clone(), &[]);
    assert_eq!(result["map"]["chapters"][0]["id"], "desk/../one");
    assert_eq!(result["map"]["createdAt"], "2026-03-08T10:12:34.125Z");
    assert_eq!(result["firstFragments"], json!([0]));
    assert!(result["parts"]["body"].as_str().unwrap().contains("One paragraph."));
    let id = &result["map"]["exportId"];
    assert_eq!(id, &json(h, key.clone(), &[])["map"]["exportId"]);
    let mut invalid = key.clone();
    invalid["word"]["chapters"] = json!([]);
    err(call(h, invalid, &[]), "configuration");
    let mut invalid = key.clone();
    invalid["word"]["createdAt"] = json!("2026-03-08T10:12:34.<Z");
    err(call(h, invalid, &[]), "configuration");
    let mut limited = key.clone();
    limited["maxBytes"] = 20.into();
    err(call(h, limited, &[]), "limit");
    let mut wrong_op = key;
    wrong_op["op"] = "export".into();
    err(call(h, wrong_op, &[]), "configuration");
    assert_eq!(call(h, request("wordDocument"), &[]).status, BINARY);
}

#[cfg(feature = "raster")]
#[test]
fn preview_exchange_is_single_use_and_document_local() {
    let h = &mut Host::default();
    let project = json!({"id":"desk","version":2,"name":"Desk","locale":"en",
        "configVersion":postext_engine::CONFIG_VERSION, "config":{},
        "chapters":[{"file":"chapter.md","title":"One"}],
        "resources":[{"id":"blue","typeId":"figure","kind":"svg","svg":{"width":60,"height":30,"fileId":"preset.json"}}]});
    let source = serde_json::to_vec(&project).unwrap();
    let graphic = br##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="30"><rect width="60" height="30" fill="#227799"/></svg>"##;
    let chapter = b"Image.\n\n::resource{id=\"blue\"}\n";
    for (name, data) in [("preset.json", source.as_slice()), ("word-art/0", graphic), ("chapter.md", chapter)] {
        json(h, json!({"op":"file","name":name}), data);
    }
    json(h, json!({"op":"open","kind":"project"}), &[]);
    let mut start = request("wordPrepare");
    start["word"]["files"] = json!(["preset.json"]);
    let end = json!({"op":"wordFinish"});
    let file = json!({"op":"wordPreview","index":0});
    err(call(h, end.clone(), &[]), "configuration");
    let sizes = json(h, start.clone(), &[]);
    assert_eq!(sizes.as_array().unwrap().len(), 1);
    let source = call(h, json!({"op":"companion","index":0}), &[]);
    assert_eq!(source.status, BINARY);
    assert!(std::str::from_utf8(&source.bytes).unwrap().contains("<svg"));
    let png = include_bytes!("../../../../../packages/postext/src/__tests__/raster/fixtures/src.png");
    err(call(h, json!({"op":"wordPreview","index":1}), png), "configuration");
    err(call(h, file.clone(), b"not a PNG"), "configuration");
    json(h, file.clone(), png);
    err(call(h, file, png), "configuration");
    let docx = call(h, end.clone(), &[]);
    assert_eq!(docx.status, BINARY);
    assert!(docx.bytes.windows(png.len()).any(|part| part == png));
    err(call(h, end.clone(), &[]), "configuration");
    json(h, start, &[]);
    json(h, json!({"op":"closeDocument"}), &[]);
    json(h, json!({"op":"open"}), b"Another document.");
    err(call(h, end, &[]), "configuration");
}
