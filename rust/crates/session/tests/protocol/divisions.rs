use super::{Host, ROMAN, call, err, json};
use serde_json::Value;

fn session(markdown: &[u8]) -> Host {
    let mut h = Host::default();
    let control: Value = serde_json::from_str(include_str!("../../../../migration/composed/word-cost.json")).unwrap();
    let bold = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-700.ttf");
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), b"")["wordDivisions"], true);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"font","family":"EB Garamond","weight":700}), bold);
    json(&mut h, json!({"op":"open","config":control["config"],"locale":"en"}), markdown);
    json(&mut h, json!({"op":"compose"}), b"");
    h
}

#[test]
fn the_line_preview_and_report_keep_the_kind_of_cut() {
    let mut h = session(b"echo **PDF/UA** end.");
    let item = json!({"op":"diagnostic","revision":0,"index":0});
    let d = json(&mut h, item.clone(), b"");
    assert_eq!(d["line"], json!({"page":0,"fragment":0,"line":1}));
    assert_eq!(d["code"], "wordDividedByCharacter");
    let page = json(&mut h, json!({"op":"page","page":0}), b"");
    let lines = &page["fragments"][0]["lines"];
    assert_eq!(lines[1]["wordDivided"], "character");
    assert_eq!(lines[1]["source"], d["source"]);
    assert_eq!(lines[2]["text"], "F/");
    assert_eq!(lines[2]["hyphenated"], true);
    assert!(lines[2].get("wordDivided").is_none());
    assert!(lines[2].get("hardHyphen").is_none());
    let mut edit = json!({"op":"preview","revision":0,"unit":"utf16","chapter":0,"start":7,"end":13});
    let trial = json(&mut h, edit.clone(), b"CLIMATE");
    assert_eq!(trial["preservesFlow"], true);
    assert_eq!(trial["lines"][1]["wordDivided"], "syllable");
    assert_eq!(trial["lines"][2]["wordDivided"], "character");
    assert_eq!(json(&mut h, item.clone(), b""), d);
    edit["op"] = json!("edit");
    let result = json(&mut h, edit, b"CLIMATE");
    assert_eq!(result["reflow"], "paragraph");
    assert_eq!(result["diagnostics"], 2);
    err(call(&mut h, item, b""), "stale-revision");
    let report = json(&mut h, json!({"op":"preflight"}), b"");
    assert!(report.get("content").is_none());
    let mut all = json(&mut h, json!({"op":"preflight","includeContent":true}), b"");
    let list = all.as_object_mut().unwrap().remove("content").unwrap();
    assert_eq!(all, report);
    assert_eq!(list, json(&mut h, json!({"op":"diagnostics"}), b""));
    assert_eq!(list[0]["severity"], "info");
    assert_eq!(list[1]["severity"], "warning");
    for i in 0..2 {
        let mut d = json(&mut h, json!({"op":"diagnostic","index":i,"revision":1}), b"");
        let line = d.as_object_mut().unwrap().remove("line").unwrap();
        assert_eq!(line["line"], i + 1);
        assert_eq!(d, list[i]);
    }
    assert!(json(&mut h, json!({"op":"diagnostic","index":2}), b"").is_null());
    for invalid in [
        json!({"op":"diagnostic","index":-1}),
        json!({"op":"diagnostic"}),
        json!({"op":"preflight","includeContent":"true"}),
    ] {
        err(call(&mut h, invalid, b""), "configuration");
    }
}

#[test]
fn a_number_or_a_hard_hyphen_does_not_inherit_the_division_flag() {
    for (text, i, label) in [("123456789012345", 1, "numberOverflow"), ("letter-press", 2, "hardHyphen")] {
        let mut h = session(format!("echo **{text}** end.").as_bytes());
        let line = json(&mut h, json!({"op":"line","page":0,"fragment":0,"line":i,"glyphs":true}), b"");
        assert_eq!(line[label], true);
        assert!(line.get("wordDivided").is_none());
        assert_eq!(line.get("wordOverflow").is_some(), i == 1);
    }
}

#[test]
fn a_document_finding_has_no_placed_line() {
    let mut h = session("🦉".as_bytes());
    let found = json(&mut h, json!({"op":"diagnostic","index":0}), b"");
    assert_eq!(found["code"], "missing-glyphs");
    assert_eq!(found.get("line"), Some(&Value::Null));
}
