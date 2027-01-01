use super::{Host, call, err, json};
use serde_json::Value;

fn formula(h: &mut Host, format: &str, tex: &str) -> Value {
    json(h, json!({"op":"formula","format":format,"tex":tex,"em":16,"display":true}), &[])
}

#[test]
fn drawing_and_markup_are_independent_of_a_book_and_prior_conversions() {
    let h = &mut Host::default();
    let features = json(h, json!({"op":"capabilities"}), &[]);
    assert_eq!(features["formula"], true);
    assert_eq!(features["formulaOmml"], cfg!(any(feature = "web", feature = "publication")));
    let entry = r"x + \text{ecuación} \tag{5}";
    let first = formula(h, "mathml", entry);
    assert_eq!(first["unknownMacros"], json!([]));
    assert!(first["mathml"].as_str().unwrap().contains(r#"<annotation encoding="application/x-tex">"#));
    let sized = json(
        h,
        json!({"op":"formula","format":"drawing","tex":entry,"em":16,
        "display":true,"containerWidthPx":424}),
        &[],
    );
    assert_eq!(sized["widthPx"].as_f64(), Some(424.));
    let svg = sized["svg"].as_str().unwrap();
    let before = sized["fallbackText"][0]["beforePath"].as_u64().unwrap() as usize;
    assert!(before > 0 && before < sized["paths"].as_array().unwrap().len());
    assert_eq!(svg.split_once("ó</text>").unwrap().0.matches("<path ").count(), before);
    let colored = formula(h, "drawing", r"\color{blue}{\text{中}}");
    assert_eq!(colored["fallbackText"][0]["fill"], "#0000ff");
    assert!(colored["svg"].as_str().unwrap().contains(r##"fill="#0000ff">中</text>"##));
    let unknown = formula(h, "mathml", r"\xyzzy");
    assert_eq!(unknown["unknownMacros"], json!([r"\xyzzy"]));
    assert_eq!(first, formula(h, "mathml", entry));
}

#[test]
fn unfinished_input_keeps_the_source_and_never_opens_markup() {
    let h = &mut Host::default();
    let empty = formula(h, "drawing", " ");
    assert_eq!(empty["paths"], json!([]));
    assert!(empty.get("error").is_none());
    let tex = r"\frac{<a&}";
    let markup = formula(h, "mathml", tex);
    let text = markup["mathml"].as_str().unwrap();
    assert!(text.contains(r"<merror><mtext>\frac{&lt;a&amp;}</mtext></merror>"), "{text}");
    assert!(markup.get("error").is_some());
    let drawing = formula(h, "drawing", tex);
    assert_eq!(drawing["tex"], tex);
    assert_eq!(drawing["error"], markup["error"]);
    assert_eq!(drawing["paths"][0]["fill"], "red");
    assert!(!drawing["svg"].as_str().unwrap().contains("<a&"));
    let invalid = json!({"op":"formula","format":"mathml","tex":"x".repeat(65_537)});
    err(call(h, invalid, &[]), "limit");
    for bad in [
        json!({"format":"drawing","tex":"x"}),
        json!({"format":"drawing","tex":"x","em":16,"lineBoxPx":true}),
        json!({"format":"mathml","display":0,"tex":"x"}),
        json!({"format":"none","tex":"x"}),
        json!({"format":"drawing","tex":1,"em":16}),
    ] {
        let mut op = bad;
        op["op"] = "formula".into();
        err(call(h, op, &[]), "configuration");
    }
    err(call(h, json!({"op":"formula","format":"mathml","tex":"x"}), b"extra"), "configuration");
    assert!(formula(h, "drawing", "x").get("error").is_none());
}

#[cfg(any(feature = "web", feature = "publication"))]
#[test]
fn office_math_can_inherit_both_properties_and_rejects_bad_sizes_and_tags() {
    let h = &mut Host::default();
    let plain = formula(h, "omml", "x");
    let plain = plain.as_str().unwrap();
    assert!(plain.starts_with("<m:oMathPara><m:oMath>"));
    assert!(!plain.contains("<w:rPr>"));
    let mut op = json!({"op":"formula","format":"omml","tex":"x","size":28});
    let sized = json(h, op.clone(), &[]);
    assert_eq!(sized.as_str().unwrap(), postext_engine::publication::word::tex_to_omml("x", false, 28).unwrap());
    op["font"] = "A&B \"Face\"".into();
    let face = json(h, op.clone(), &[]);
    assert!(face.as_str().unwrap().contains(
        r#"<w:rFonts w:ascii="A&amp;B &quot;Face&quot;" w:hAnsi="A&amp;B &quot;Face&quot;"/><w:sz w:val="28"/>"#
    ));
    for size in [0, 1, 3277, 65536] {
        op["size"] = size.into();
        err(call(h, op.clone(), &[]), "configuration");
    }
    for (font, tex) in [("A".repeat(65_536), "x".to_owned()), ("&".repeat(50_000), "x+".repeat(30))] {
        let request = json!({"op":"formula","format":"omml","tex":tex,"font":font});
        err(call(h, request, &[]), "limit");
    }
    for tex in [r"x\tag{3}", r"\frac{a}", r"\xyzzy"] {
        err(call(h, json!({"op":"formula","format":"omml","tex":tex,"display":true}), &[]), "unsupported");
    }
}
