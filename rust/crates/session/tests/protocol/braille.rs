use super::{Host, call, err, json};

#[test]
fn the_embosser_reads_cells_and_pef_before_print_layout() {
    let h = &mut Host::default();
    assert_eq!(json(h, json!({"op":"capabilities"}), &[])["braillePages"], true);
    json(h, json!({"op":"open","name":"Technical name"}), b"One line.");
    let mut request = json!({"op":"braillePages","sourceId":"part & one","lang":"es",
        "braille":{"grade":2,"cellsPerLine":18,"linesPerPage":6,"omitImplicitTitle":true}});
    let read = json(h, request.clone(), &[]);
    assert_eq!(read["title"], "part & one");
    assert_eq!(read["lang"], "es");
    assert_eq!(read["pages"].as_array().unwrap().len(), 1);
    assert_eq!(read["pages"][0].as_array().unwrap().len(), 6);
    assert_eq!(read["settings"]["code"], "es");
    assert_eq!(read["settings"]["grade"], 1);
    assert_eq!(read["warnings"][0]["code"], "gradeUnavailable");
    assert!(read["brf"].as_str().unwrap().ends_with("\r\n\u{c}"));
    request["pef"] = json!({"identifier":"A&B","date":"2026-12-30","duplex":true});
    let direct = json(h, request.clone(), &[]);
    assert!(direct.get("pages").is_none() && direct.get("brf").is_none());
    assert_eq!(direct["pageCount"], 1);
    assert_eq!(direct["settings"], read["settings"]);
    assert_eq!(direct["warnings"], read["warnings"]);
    let xml = direct["pef"].as_str().unwrap();
    for token in ["<dc:identifier>A&amp;B</dc:identifier>", "part &amp; one", "2026-12-30", "duplex=\"true\""] {
        assert!(xml.contains(token), "{token}");
    }
    request["pef"] = true.into();
    err(call(h, request, &[]), "configuration");
    err(call(h, json!({"op":"braillePages","suppliedCitations":true}), &[]), "configuration");
    assert_eq!(json(h, json!({"op":"braillePages","lang":"fr"}), &[])["settings"]["code"], "fr");
}

#[test]
fn an_explicit_title_can_equal_the_temporary_filename() {
    let h = &mut Host::default();
    json(h, json!({"op":"open"}), b"---\ntitle: chapter-0.md\n---\n\nBody.");
    let got = json(h, json!({"op":"braillePages","sourceId":"first","braille":{"omitImplicitTitle":true}}), &[]);
    assert_eq!(got["title"], "chapter-0.md");
    assert!(got["pages"].as_array().unwrap().len() > 1);
}

#[test]
fn standalone_braille_observes_each_substitution_across_runs() {
    let h = &mut Host::default();
    assert_eq!(json(h, json!({"op":"capabilities"}), &[])["brailleText"], true);
    let s = json(h, json!({"op":"brailleNormalize","text":"\t e\u{301}\u{ad}‐\u{fffc}‑\n \u{200b}"}), &[]);
    assert_eq!(s, " é-- ");
    let mut request = json!({"op":"brailleText","code":"es","grade":1,"report":true,
        "pieces":[{"text":"234a"},{"text":"e☃@øä☃"},{"cells":"⠹⠀⠼"}]});
    let result = json(h, request.clone(), &[]);
    let cells = result["cells"].as_str().unwrap();
    assert!(cells.starts_with("⠼⠃⠉⠙⠐⠁⠐⠑"));
    assert!(cells.ends_with("⠹⠀⠼"));
    assert_eq!(
        result["events"],
        json!([
            ["untranslated", "☃"],
            ["borrowed", "@"],
            ["untranslated", "ø"],
            ["accent", "ä"],
            ["untranslated", "☃"]
        ])
    );
    request["report"] = false.into();
    assert_eq!(json(h, request.clone(), &[]), json!({"cells":cells,"events":[]}));
    request["pieces"] = json!([{"text":"a"},{"cells":"⠏"},{"text":"a"}]);
    request["table"] = json!({"id":"es","digits":{},"letters":{"a":"⠁⠃"}});
    assert_eq!(json(h, request.clone(), &[])["cells"], "⠁⠃⠏⠁⠃");
    request.as_object_mut().unwrap().remove("table");
    assert_eq!(json(h, request, &[])["cells"], "⠁⠏⠁");
    let wrapped =
        json(h, json!({"op":"brailleWrap","width":5,"first":2,"runover":3,"text":"⠁⠃⠉⠙⠑⠋","hyphen":"⠤"}), &[]);
    assert_eq!(wrapped, json!(["⠀⠁⠃⠉⠤", "⠀⠀⠙⠑⠋"]));
}

#[test]
fn malformed_or_unbounded_braille_requests_do_not_poison_a_session() {
    let h = &mut Host::default();
    let mut request = json!({"op":"brailleText","code":"ueb","grade":1,"pieces":[{"text":"a","cells":"⠏"}]});
    err(call(h, request.clone(), &[]), "configuration");
    request["pieces"] = json!([{"text":"a".repeat(8192)}]);
    request["table"] = json!({"id":"ueb","digits":{},"letters":{"a":"⠁".repeat(8192)}});
    err(call(h, request.clone(), &[]), "limit");
    request["code"] = "es".into();
    err(call(h, request, &[]), "configuration");
    let wide = json!({"op":"brailleWrap","width":u32::MAX,"first":1,"runover":u32::MAX,"text":"⠁","hyphen":"⠤"});
    err(call(h, wide, &[]), "limit");
    assert_eq!(json(h, json!({"op":"brailleText","code":"fr","grade":1,"pieces":[{"text":"æ"}]}), &[])["cells"], "⠜");
}
