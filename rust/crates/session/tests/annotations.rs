//! The `annotation` operation answers with the ink of the marks of the
//! source, for the texts of `migration/annotations.mjs`.
use postext_session::{FAILURE, Host, JSON};
use serde_json::{Value, json};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/");

fn call(h: &mut Host, op: Value, raw: &[u8]) -> (u32, Value) {
    let mut input = serde_json::to_vec(&op).unwrap();
    let n = input.len();
    input.extend_from_slice(raw);
    let reply = h.call(&input, n);
    (reply.status, serde_json::from_slice(&reply.bytes).unwrap())
}
fn json(h: &mut Host, op: Value, raw: &[u8]) -> Value {
    let (status, value) = call(h, op, raw);
    assert_eq!(status, JSON, "{value}");
    value
}

#[test]
fn a_mark_is_found_by_block_and_number() {
    let data: Value = serde_json::from_str(include_str!("../../../migration/annotations.json")).unwrap();
    let mut seen = 0;
    for case in data["cases"].as_array().unwrap() {
        let marks = case["marks"].as_array().unwrap();
        if marks.is_empty() {
            continue;
        }
        let mut h = Host::default();
        for (family, weight, file) in [
            ("EB Garamond", 400, "postext-cli/fonts/EBGaramond-400.ttf"),
            ("Open Sans", 600, "postext-cli/fonts/OpenSans-600.ttf"),
            ("Amiri", 400, "postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf"),
        ] {
            let bytes = std::fs::read(format!("{FONTS}{file}")).unwrap();
            json(&mut h, json!({"op":"font","family":family,"weight":weight}), &bytes);
        }
        let text = case["markdown"].as_str().unwrap();
        json(&mut h, json!({"op":"open","locale":case["config"]["locale"],"config":case["config"]}), text.as_bytes());
        let pages = json(&mut h, json!({"op":"compose"}), &[])["pages"].as_u64().unwrap();
        assert_eq!(pages, case["pages"]);
        for mark in marks {
            // The block that holds the mark, found by its source.
            let start = mark[0].as_u64().unwrap();
            let caret = json(&mut h, json!({"op":"caret","chapter":0,"utf16":start}), &[]);
            let ask = json!({"op":"annotation","chapter":0,"block":caret["block"][1],"annotation":0});
            let found = json(&mut h, ask.clone(), &[]);
            let list = found.as_array().unwrap();
            // The same as selecting its interval.
            let ends = json!({"anchor":{"chapter":0,"utf16":mark[0]},"focus":{"chapter":0,"utf16":mark[1]}});
            assert_eq!(found, json(&mut h, json!({"op":"select","selections":[ends]}), &[]));
            let row = case["ranges"].as_array().unwrap().iter().find(|r| r["range"] == *mark).unwrap();
            let sheets = |rows: &[Value], page: &dyn Fn(&Value) -> u64| {
                let mut list: Vec<_> = rows.iter().map(page).collect();
                list.dedup();
                list
            };
            let expected = sheets(row["pieces"].as_array().unwrap(), &|p| p[0].as_u64().unwrap());
            assert_eq!(sheets(list, &|h| h["page"].as_u64().unwrap()), expected, "{}", case["key"]);
            // A window of pages gives those pages, and no other.
            let mut parts = vec![];
            for page in 0..pages {
                let mut ask = ask.clone();
                ask["fromPage"] = page.into();
                ask["toPage"] = (page + 1).into();
                let part = json(&mut h, ask, &[]);
                assert!(part.as_array().unwrap().iter().all(|h| h["page"] == page));
                parts.extend(part.as_array().unwrap().clone());
            }
            assert_eq!(&parts, list);
            for (key, value) in
                [("annotation", json!(9)), ("block", json!(99)), ("chapter", json!(1)), ("toPage", json!(99))]
            {
                let mut ask = ask.clone();
                ask[key] = value;
                let (status, error) = call(&mut h, ask, &[]);
                assert_eq!((status, &error["code"]), (FAILURE, &json!("invalid-position")), "{key}");
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 4);
}
