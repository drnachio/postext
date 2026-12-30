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
