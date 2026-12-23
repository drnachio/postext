use super::{Host, ROMAN, call, err, json};

#[test]
fn the_current_fence_owns_the_group_children_and_its_notices() {
    let mut h = Host::default();
    let attr = "count=6 flow=zigzag";
    let src = format!("Marée.\n\n:::columns{{{attr} rule}}\nA.\n\nB.\n\nC.\n\nD.\n\nE.\n\nF.\n:::\n\nAfter.");
    let cap = json(&mut h, json!({"op":"capabilities"}), b"");
    assert_eq!(cap["columnGroups"], true);
    let pt = |n| json!({"value":n,"unit":"pt"});
    let config = json!({"layout":{"layoutType":"single"},
                        "page":{"dpi":72,"width":pt(240),"height":pt(300),
                            "margins":{"top":pt(20),"bottom":pt(20),"left":pt(20),"right":pt(20)}},
                        "header":{"elements":[]},"footer":{"elements":[]},
                        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(10),"lineHeight":pt(13),
                                    "paragraphSpacing":false,"firstLineIndent":pt(0)}});
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":config}), src.as_bytes());
    assert_eq!(json(&mut h, json!({"op":"compose"}), b"")["pages"], 1);
    let page = json(&mut h, json!({"op":"page","page":0}), b"");
    let f = &page["fragments"][1];
    let group = &f["callout"]["groups"][0];
    assert_eq!(group["block"], json!([0, 1]));
    assert_eq!(group["source"], f["source"]);
    assert_eq!(group["source"]["start"], json!({"utf8":9,"utf16":8}));
    assert_eq!(group["source"]["end"]["utf8"], src.rfind(":::").unwrap() + 3);
    assert_eq!(group["columns"][5]["bounds"], json!([197.5, 33.0, 22.5, 13.0]));
    assert_eq!(group["columns"][5]["children"], json!([7, 8]));
    assert_eq!(group["rules"].as_array().unwrap().len(), 5);
    assert_eq!(page["fragments"][7]["lines"][0]["text"], "F.");
    let query = json!({"op":"columnNotices","revision":0});
    let warnings = json(&mut h, query.clone(), b"");
    assert_eq!(warnings[0]["kind"], "columnsFlowUnknown");
    assert_eq!(warnings[0]["value"], "zigzag");
    assert_eq!(warnings[1]["kind"], "columnsTooNarrow");
    assert_eq!(warnings[1]["widthPx"], 22.5);
    assert_eq!(warnings[1]["source"]["end"]["utf8"], src.find('}').unwrap() + 1);
    let start = src.find(attr).unwrap();
    json(
        &mut h,
        json!({"op":"edit","revision":0,"unit":"utf8","chapter":0,
                       "start":start,"end":start+attr.len()}),
        b"count=2 flow=snake",
    );
    err(call(&mut h, query, b""), "stale-revision");
    assert_eq!(json(&mut h, json!({"op":"columnNotices","revision":1}), b""), json!([]));
    let now = json(&mut h, json!({"op":"fragment","page":0,"fragment":1}), b"");
    let next = &now["callout"]["groups"][0];
    assert_eq!(next["columns"][1]["children"], json!([5, 8]));
    assert_eq!(next["rules"].as_array().unwrap().len(), 1);
    assert_eq!(group["rules"].as_array().unwrap().len(), 5);
}
