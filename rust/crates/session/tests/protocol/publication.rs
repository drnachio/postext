use super::*;

#[test]
fn logical_publications_do_not_require_fonts_and_preserve_findings() {
    let mut h = Host::default();
    let info = json(&mut h, json!({"op":"capabilities"}), b"");
    for name in ["brf", "pef"] {
        assert!(info["manuscriptFormats"].as_array().unwrap().iter().any(|v| v == name));
    }
    let source = br"An equation $x^2+1$ and $\unknown{x}$.";
    json(&mut h, json!({"op":"open","name":"A & B"}), source);
    let diagnostics = json!({"op":"exportDiagnostics"});
    assert_eq!(json(&mut h, diagnostics.clone(), b""), json!([]));
    let binary = call(&mut h, json!({"op":"export","format":"brf"}), b"");
    assert_eq!(binary.status, BINARY);
    assert!(binary.bytes.ends_with(b"\r\n\x0c"));
    let warnings = json(&mut h, diagnostics.clone(), b"");
    assert_eq!(warnings[0]["code"], "braille.mathFallback");
    for opts in [json!({"grade":3}), json!({"code":"en"}), json!({"duplex":42})] {
        err(call(&mut h, json!({"op":"export","format":"pef","braille":opts}), b""), "configuration");
    }
    err(call(&mut h, json!({"op":"export","format":"svg"}), b""), "layout");
    assert_eq!(json(&mut h, diagnostics.clone(), b""), warnings);
    let record = call(
        &mut h,
        json!({"op":"export","format":"pef","metadata":{"title":"Café & Co","date":"2026-03-01"},
        "braille":{"duplex":true,"mathCode":"latex","cellsPerLine":23}}),
        b"",
    );
    assert_eq!(record.status, BINARY);
    let xml = std::str::from_utf8(&record.bytes).unwrap();
    assert!(xml.contains("<dc:title>Café &amp; Co</dc:title>"));
    assert!(xml.contains("<dc:date>2026-03-01</dc:date>"));
    assert!(xml.contains("duplex=\"true\"") && xml.contains("cols=\"23\""));
    assert_eq!(json(&mut h, diagnostics, b""), json!([]));
}

#[test]
fn epub_covers_and_reports_belong_to_the_last_successful_publication() {
    let h = &mut Host::default();
    assert_eq!(json(h, json!({"op":"capabilities"}), &[])["epubReport"], true);
    let report = json!({"op":"epubReport"});
    let cover =
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="160"><rect width="100" height="100"/></svg>"#;
    let manifest = br#"{"version":2,"name":"X","id":"x","chapters":[{"file":"a.md","title":"Test"}]}"#;
    json(h, json!({"op":"font","family":"EB Garamond","redistributable":true}), ROMAN);
    for (name, data) in [("preset.json", manifest.as_slice()), ("a.md", b"# Test\n\nLights."), ("picture", cover)] {
        json(h, json!({"op":"file","name":name}), data);
    }
    json(h, json!({"op":"open","kind":"project"}), &[]);
    json(h, json!({"op":"compose"}), &[]);
    assert!(json(h, report.clone(), &[]).is_null());
    for name in ["epub", "epub-fixed"] {
        let options = json!({"coverFile":"picture","kindlePanelView":false});
        let file = call(h, json!({"op":"export","format":name,"epub":options}), &[]);
        assert_eq!(file.status, BINARY, "{}", String::from_utf8_lossy(&file.bytes));
        let data = json!({"op":"export","format":name,"epub":{"coverData":true}});
        let supplied = call(h, data.clone(), cover);
        assert_eq!(supplied.status, BINARY, "{}", String::from_utf8_lossy(&supplied.bytes));
        assert_eq!(supplied.bytes, file.bytes);
        err(call(h, data, &[]), "configuration");
        for (format, opts) in [
            ("html", json!({"coverData":true})),
            (name, json!({"coverFile":"picture","coverData":true})),
            (name, json!({"coverData":false})),
            (name, json!({})),
        ] {
            err(call(h, json!({"op":"export","format":format,"epub":opts}), cover), "configuration");
        }
        let path = b"OEBPS/images/cover.svg";
        assert!(file.bytes.windows(path.len()).any(|w| w == path));
        let weight = json(h, report.clone(), &[]);
        assert_eq!(weight["totalBytes"], file.bytes.len());
        assert!(weight["byKind"]["image"].as_u64().unwrap() > 0);
        assert!(weight["delivery"]["marketplace"].is_string());
        assert!(weight["heaviest"].is_array());
        for (format, opts) in [("html", options), (name, json!({"name":"extra"})), (name, json!({"kindlePanelView":1}))]
        {
            err(call(h, json!({"op":"export","format":format,"epub":opts}), &[]), "configuration");
        }
        err(call(h, json!({"op":"export","format":name,"epub":{"coverFile":"missing"}}), &[]), "resource");
        assert_eq!(json(h, report.clone(), &[]), weight);
        let same = json!({"coverData":true,"coverShowsFirstPage":true});
        let file = call(h, json!({"op":"export","format":name,"epub":same}), cover);
        assert_eq!(file.status, BINARY, "{}", String::from_utf8_lossy(&file.bytes));
        let present = |name: &[u8]| file.bytes.windows(name.len()).any(|w| w == name);
        assert!(present(path));
        assert_eq!(present(b"/cover.xhtml"), name == "epub");
        assert_eq!(json(h, report.clone(), &[])["totalBytes"], file.bytes.len());
    }
    assert_eq!(call(h, json!({"op":"export","format":"html"}), &[]).status, BINARY);
    assert!(json(h, report.clone(), &[]).is_null());
    let file = call(h, json!({"op":"export","format":"epub"}), &[]);
    assert_eq!(file.status, BINARY);
    assert_eq!(json(h, report.clone(), &[])["byKind"]["image"], 0);
    json(h, json!({"op":"closeDocument"}), &[]);
    json(h, json!({"op":"open"}), b"Another project");
    assert!(json(h, report, &[]).is_null());
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn the_bundled_copy_of_a_withheld_family_does_not_displace_its_registered_stand_in() {
    let h = &mut Host::default();
    json(h, json!({"op":"font","family":"Open","redistributable":true}), ROMAN);
    let config = json!({
        "bodyText":{"fontFamily":"EB Garamond"},
        "customFonts":[{"name":"EB Garamond","variants":[],"redistributable":false,"fallback":"Open"}]
    });
    let text = b"The lamp in the shop window.";
    json(h, json!({"op":"open","bundledFallbacks":true,"config":config}), text);
    json(h, json!({"op":"compose"}), &[]);
    let epub = call(h, json!({"op":"export","format":"epub"}), &[]);
    assert_eq!(epub.status, BINARY);
    assert!(json(h, json!({"op":"epubReport"}), &[])["byKind"]["font"].as_u64().unwrap() > 0);
    let news = json(h, json!({"op":"diagnostics"}), &[]);
    assert!(news.as_array().unwrap().iter().any(|d| d["code"] == "fontStandIn" && d["details"]["fallback"] == "Open"));

    // An actual private file must keep its permission even if the host
    // registered it as shareable before opening this document.
    json(h, json!({"op":"closeDocument"}), &[]);
    json(h, json!({"op":"font","family":"EB Garamond","redistributable":true}), ROMAN);
    json(h, json!({"op":"open","bundledFallbacks":true,"config":config}), text);
    json(h, json!({"op":"compose"}), &[]);
    assert_eq!(call(h, json!({"op":"export","format":"epub"}), &[]).status, BINARY);
    assert_eq!(json(h, json!({"op":"epubReport"}), &[])["byKind"]["font"], 0);
}

#[cfg(feature = "course")]
#[test]
fn the_course_keeps_the_selected_units_layout_and_version() {
    let h = &mut Host::default();
    json(h, json!({"op":"font","family":"EB Garamond","redistributable":true}), ROMAN);
    assert_eq!(json(h, json!({"op":"capabilities"}), &[])["courseOptions"], true);
    let source = "a😀b\n\n## Unit\n\nText.\n\n:::pagebreak\n\nMore.";
    json(h, json!({"op":"open"}), source.as_bytes());
    json(h, json!({"op":"compose"}), &[]);
    let request = |options: Value| json!({"op":"export","format":"scorm","scorm":options});
    let chapter = |start| json!([{"title":"Topic","children":[{"title":"First","doc":0,"range":{"start":start}}]}]);
    for (version, schema) in [("1.2", "imscp_rootv1p1p2.xsd"), ("2004", "imsss_v1p0.xsd")] {
        for layout in ["reflowable", "fixed"] {
            let options = json!({"version":version,"layout":layout,"items":chapter(6),"passingScore":75});
            let file = call(h, request(options), &[]);
            assert_eq!(file.status, BINARY, "{}", String::from_utf8_lossy(&file.bytes));
            let member = |s: &str| file.bytes.windows(s.len()).any(|w| w == s.as_bytes());
            assert!(member(schema), "{version}");
            assert!(member("imsmanifest.xml"));
            assert_eq!(member("content/text/chapter-001.xhtml"), layout == "reflowable");
            assert_eq!(member("content/pages/page-0001.xhtml"), layout == "fixed");
        }
    }
    for settings in [
        json!({"version":"2"}),
        json!({"layout":"print"}),
        json!({"opt":0}),
        json!({"passingScore":"75"}),
        json!({"items":[{"title":"mixed","doc":0,"children":[]}]}),
        json!({"items":[{"doc":0}]}),
        json!({"items":[{"title":"none","range":{"start":0}}]}),
        json!({"items":[{"title":"bad","doc":0,"range":{"start":0,"stop":1}}]}),
    ] {
        err(call(h, request(settings), &[]), "configuration");
    }
    for start in [2, 300] {
        err(call(h, request(json!({"items":chapter(start)})), &[]), "invalid-position");
    }
    err(call(h, request(json!({"items":[]})), &[]), "export");
    err(call(h, json!({"op":"export","format":"epub","scorm":{}}), &[]), "configuration");
}

#[test]
fn html_versions_share_a_project_but_each_must_be_composed() {
    let h = &mut Host::default();
    json(h, json!({"op":"font","family":"EB Garamond","redistributable":true}), ROMAN);
    let source = b":::when{paper}\nPAPERONLY\n:::\n\n:::when{screen}\nSCREENONLY\n:::\n";
    let config = json!({"conditions":{"axes":{"edition":{"values":["paper","screen"],
        "labels":{"paper":"On paper","screen":"On screen"}}},"active":"paper",
        "variants":{"paper":{"edition":"paper"},"screen":{"edition":"screen"}}}});
    let open = |versions: Value| json!({"op":"open","kind":"markdown","config":config,"htmlVersions":versions});
    let next = json!({"op":"nextHtmlVersion"});
    let export = json!({"op":"export","format":"html"});
    for names in [
        json!([]),
        json!(["paper"]),
        json!(["paper", "screen", "paper"]),
        json!(["screen", "other"]),
        json!([1, "screen"]),
    ] {
        err(call(h, open(names), source), "configuration");
    }
    assert_eq!(json(h, json!({"op":"capabilities"}), &[])["htmlVersions"], true);
    json(h, open(json!(["screen", "paper"])), source);
    assert_eq!(call(h, next.clone(), &[]).status, FAILURE);
    json(h, json!({"op":"compose"}), &[]);
    err(call(h, export.clone(), &[]), "configuration");
    err(call(h, json!({"op":"export","format":"epub"}), &[]), "configuration");
    err(call(h, json!({"op":"edit","chapter":0,"start":0,"end":0}), b"insert"), "configuration");
    assert_eq!(json(h, next.clone(), &[])["name"], "paper");
    assert_eq!(call(h, export.clone(), &[]).status, FAILURE);
    json(h, json!({"op":"compose"}), &[]);
    err(call(h, next, &[]), "configuration");
    for format in ["html", "html-flow"] {
        let reply = call(h, json!({"op":"export","format":format,"html":{"sideBySide":true}}), &[]);
        assert_eq!(reply.status, BINARY, "{}", String::from_utf8_lossy(&reply.bytes));
        let html = String::from_utf8(reply.bytes).unwrap();
        assert!(html.contains(r#""initial":"screen""#));
        assert!(html.contains("On paper") && html.contains("On screen"));
        let (first, rest) = html.split_once(r#"<template data-pt-version="paper">"#).unwrap();
        assert!(first.contains("SCREENONLY") && !first.contains("PAPERONLY"));
        assert!(rest.contains("PAPERONLY") && !rest.contains("SCREENONLY"));
        if format == "html" {
            assert!(first.contains(r#"data-mode="multi""#));
        }
    }
    json(h, json!({"op":"closeDocument"}), &[]);
    json(h, json!({"op":"open","kind":"markdown","config":config}), source);
    json(h, json!({"op":"compose"}), &[]);
    for opts in [json!({"typo":1}), json!({"sideBySide":0})] {
        err(call(h, json!({"op":"export","format":"html","html":opts}), &[]), "configuration");
    }
    err(call(h, json!({"op":"export","format":"epub","html":{}}), &[]), "configuration");
    let plain = String::from_utf8(call(h, export, &[]).bytes).unwrap();
    assert!(plain.contains("PAPERONLY") && !plain.contains("SCREENONLY"));
    assert!(!plain.contains("pt-versions-data") && plain.contains(r#"data-mode="single""#));
}

#[test]
fn idml_conditions_apply_before_layout_and_only_to_this_project() {
    let h = &mut Host::default();
    json(h, json!({"op":"font","family":"EB Garamond","redistributable":true}), ROMAN);
    let source = b":::when{teacher}\nSolutions\n:::\n\n:::when{student}\nQuestions\n:::\n";
    let config = json!({"conditions":{"axes":{"audience":{"values":["student","teacher"]}},
        "variants":{"teacher":{"audience":"teacher"},"student":{"audience":"student"}},"active":"student"}});
    let open = |choice| json!({"op":"open","idmlConditions":choice,"config":config});
    err(call(h, open("unknown"), source), "configuration");
    let mut both = open("all");
    both["htmlVersions"] = json!(["student", "teacher"]);
    err(call(h, both, source), "configuration");
    assert_eq!(json(h, json!({"op":"capabilities"}), &[])["idmlConditions"], true);
    for (choice, first) in [("all", "Solutions"), ("active", "Questions")] {
        json(h, open(choice), source);
        json(h, json!({"op":"compose"}), &[]);
        let line = json(h, json!({"op":"line","page":0,"fragment":0,"line":0}), &[]);
        assert_eq!(line["text"], first, "{line}");
        let reply = call(h, json!({"op":"export","format":"idml","embedFonts":true}), &[]);
        assert_eq!(reply.status, BINARY, "{}", String::from_utf8_lossy(&reply.bytes));
        let files = json(h, json!({"op":"companions"}), &[]);
        assert_eq!(files.as_array().unwrap().len(), 1, "{files}");
        assert_eq!(call(h, json!({"op":"companion","index":0}), &[]).bytes, ROMAN);
        json(h, json!({"op":"closeDocument"}), &[]);
    }
}
