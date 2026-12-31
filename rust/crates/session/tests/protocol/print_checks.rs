use super::*;

#[test]
fn print_checks_keep_the_page_number_and_offset_without_the_tree() {
    let mut h = Host::default();
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["printChecks"], true);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let config = json!({
        "layout":{"layoutType":"single"},
        "page":{"margins":{"top":{"value":2,"unit":"mm"}}},
        "print":{"preflight":{"minOfficeMargin":{"value":8,"unit":"mm"}}}
    });
    let text = "Árbol and **bold**.\n\n:::pagebreak\n\nLast.";
    json(&mut h, json!({"op":"open","config":config}), text.as_bytes());
    json(&mut h, json!({"op":"compose"}), &[]);
    let start = json!({"pageIndexOffset":9,"pageNumbering":{"startAt":12}});
    json(&mut h, json!({"op":"placeInBook","revision":0,"start":start}), &[]);
    let read = |h: &mut Host, scope: &str| json(h, json!({"op":"printChecks","scope":scope,"revision":1}), &[]);
    let office = read(&mut h, "office");
    assert_eq!(office["pageIndexOffset"], 9);
    assert_eq!(office["pageNumbers"], json!([12, 13]));
    let issues = office["issues"].as_array().unwrap();
    assert_eq!(issues.len(), 2, "{office}");
    for (i, issue) in issues.iter().enumerate() {
        assert_eq!(issue["kind"], "officeMargin");
        assert_eq!(issue["pageIndex"], i + 9);
    }
    let mut expected = json(&mut h, json!({"op":"preflight"}), &[]);
    for i in expected["issues"].as_array_mut().unwrap() {
        i["pageIndex"] = (i["pageIndex"].as_u64().unwrap() + 9).into();
    }
    assert_eq!(read(&mut h, "press")["issues"], expected["issues"]);
    let cmyk = read(&mut h, "cmyk");
    assert!(cmyk["issues"].as_array().unwrap().len() > issues.len());
    for command in [
        json!({"op":"printChecks"}),
        json!({"op":"printChecks","scope":"preview"}),
        json!({"op":"printChecks","scope":"office","profileFile":"input.icc"}),
        json!({"op":"printChecks","scope":"cmyk","profileFile":42}),
    ] {
        err(call(&mut h, command, &[]), "configuration");
    }
    assert_eq!(
        call(&mut h, json!({"op":"printChecks","scope":"cmyk","profileFile":"missing.icc"}), &[]).status,
        FAILURE
    );
    assert_eq!(read(&mut h, "office"), office);
}
