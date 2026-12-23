use super::{Host, ROMAN, call, err, json};
use serde_json::Value;

#[test]
fn content_notices_and_callout_overflow_use_the_same_revision() {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/callout-warning.json")).unwrap();
    let mut h = Host::default();
    let input = v["markdown"].as_str().unwrap();
    let extra = v["insert"].as_str().unwrap();
    let at = input.find("Three.").unwrap();
    let capabilities = json(&mut h, json!({"op":"capabilities"}), b"");
    for key in ["calloutOverflow", "contentNotices"] {
        assert_eq!(capabilities[key], true);
    }
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":v["config"],"locale":"en"}), input.as_bytes());
    json(&mut h, json!({"op":"compose"}), b"");
    let inspect = json!({"op":"contentNotices","revision":0});
    let list = json(&mut h, inspect.clone(), b"");
    assert_eq!(list.as_array().unwrap().len(), 1);
    let table = &list[0];
    assert_eq!(table["kind"], "gfmConverted");
    assert_eq!(table["construct"], "table");
    assert_eq!(table["resourceId"], "gfm-table-f8ff80642b");
    let start = input.find("| East").unwrap();
    assert_eq!(table["source"]["start"]["utf8"], start);
    assert_eq!(table["source"]["start"]["utf16"], start - 1);
    let all = json(&mut h, json!({"op":"diagnostics"}), b"");
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
    let overflow = &all[0];
    assert_eq!(overflow["code"], "calloutOverflow");
    assert_eq!(overflow["page"], 1);
    assert_eq!(overflow["columnIndex"], 0);
    assert_eq!(overflow["overflowPx"], 4.);
    assert_eq!(overflow["source"]["start"]["utf16"], 8);
    assert_eq!(overflow["source"]["end"]["utf8"], input.find("\n\nAfter.").unwrap());
    let mut indexed = json(&mut h, json!({"op":"diagnostic","revision":0,"index":0}), b"");
    assert_eq!(indexed.as_object_mut().unwrap().remove("line"), Some(Value::Null));
    assert_eq!(&indexed, overflow);
    let report = json(&mut h, json!({"op":"preflight","includeContent":true}), b"");
    assert_eq!(report["content"], all);
    assert_eq!(report["critical"], false);
    json(&mut h, json!({"op":"edit","unit":"utf8","start":at,"end":at,"revision":0,"chapter":0}), extra.as_bytes());
    err(call(&mut h, inspect, b""), "stale-revision");
    let next = json(&mut h, json!({"op":"contentNotices","revision":1}), b"");
    assert_eq!(next[0]["resourceId"], table["resourceId"]);
    assert_eq!(next[0]["source"]["start"]["utf8"], start + extra.len());
    assert_eq!(json(&mut h, json!({"op":"diagnostics"}), b""), json!([]));
}
