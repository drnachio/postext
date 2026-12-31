use postext_session::{BINARY, FAILURE, Host, JSON, Reply, VERSION};
use serde_json::{Value, json};
const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn call(h: &mut Host, op: Value, raw: &[u8]) -> Reply {
    let mut input = serde_json::to_vec(&op).unwrap();
    let n = input.len();
    input.extend_from_slice(raw);
    h.call(&input, n)
}
fn json(h: &mut Host, cmd: Value, raw: &[u8]) -> Value {
    let reply = call(h, cmd, raw);
    let value: Value = serde_json::from_slice(&reply.bytes).unwrap();
    assert_eq!(reply.status, JSON, "{value}");
    value
}
fn err(reply: Reply, code: &str) {
    assert_eq!(reply.status, FAILURE);
    let value: Value = serde_json::from_slice(&reply.bytes).unwrap();
    assert_eq!(value["code"], code, "{value}");
}

#[test]
fn standalone_hyphenation_honours_overrides_and_does_not_change_other_queries_or_pages() {
    let mut h = Host::default();
    let mut other = Host::default();
    let query = json!({"op":"hyphenate","locale":"en-us"});
    let input = b"An extraordinary undertaking.";
    let original = json(&mut h, query.clone(), input);
    assert!(original.as_str().unwrap().contains('\u{ad}'));
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["hyphenate"], true);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open"}), input);
    json(&mut h, json!({"op":"compose"}), &[]);
    let page = call(&mut h, json!({"op":"pageTree","page":0}), &[]).bytes;
    let settings =
        json!({"exceptions":["extra-ordinary","undertaking"],"exceptionsByLanguage":{"en-us":["extraord-inary"]}});
    json(&mut h, json!({"op":"setHyphenationRules","settings":settings}), &[]);
    assert_eq!(json(&mut h, query.clone(), input), "An extraord\u{ad}inary undertaking.");
    assert_eq!(json(&mut other, query.clone(), input), original);
    assert_eq!(json(&mut h, json!({"op":"hyphenate","locale":"en-us","dictionaryOnly":true}), input), original);
    let config = json!({"limits":{"minWordLength":40}});
    json(&mut h, json!({"op":"setHyphenationRules","settings":config}), &[]);
    assert_eq!(json(&mut h, query.clone(), input), std::str::from_utf8(input).unwrap());
    err(call(&mut h, json!({"op":"setHyphenationRules","settings":{"names":[12]}}), &[]), "configuration");
    assert_eq!(json(&mut h, query.clone(), input), std::str::from_utf8(input).unwrap());
    json(&mut h, json!({"op":"setHyphenationRules","settings":{}}), &[]);
    assert_eq!(json(&mut h, query.clone(), input), original);
    err(call(&mut h, query, &[0xff]), "configuration");
    assert_eq!(call(&mut h, json!({"op":"pageTree","page":0}), &[]).bytes, page);
}

#[test]
fn format_csl_uses_the_book_processor_before_and_after_a_document() {
    let mut h = Host::default();
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["formatCsl"], true);
    let mut q = json!({"op":"formatCsl", "style":"ieee", "locale":"en-US"});
    let info = json(&mut h, q.clone(), &[]);
    assert_eq!(info["kind"], "in-text");
    assert_eq!(info["numeric"], true);
    assert_eq!(info["terms"]["and"], "and");
    q["localeXml"] = json!(r#"<locale xml:lang="en-US"><terms><term name="and">plus</term></terms></locale>"#);
    assert_eq!(json(&mut h, q.clone(), &[])["terms"]["and"], "plus");
    q.as_object_mut().unwrap().remove("localeXml");
    q["items"] = json!([{"id":"a","type":"book","title":"Alpha"},{"id":"b","type":"book","title":"Beta"}]);
    q["clusters"] = json!([{"items":[{"id":"b"}]},{"items":[{"id":"a"}]}]);
    q["ids"] = json!(["a"]);
    let out = json(&mut h, q.clone(), &[]);
    assert_eq!(out["numbers"]["b"], 1);
    assert_eq!(out["citations"], json!(["[1]", "[2]"]));
    let bib = out["bibliography"]["entries"].as_array().unwrap();
    assert_eq!(bib.len(), 1);
    assert!(bib[0]["html"].as_str().unwrap().contains("Alpha"));
    json(&mut h, json!({"op":"font", "family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open"}), b"A book");
    json(&mut h, json!({"op":"compose"}), &[]);
    let page = call(&mut h, json!({"op":"pageTree","page":0}), &[]);
    assert_eq!(page.status, BINARY);
    assert_eq!(json(&mut h, q.clone(), &[]), out);
    q["clusters"] = json!([{"items":[false]}]);
    err(call(&mut h, q, &[]), "configuration");
    assert_eq!(call(&mut h, json!({"op":"pageTree","page":0}), &[]).bytes, page.bytes);
}

#[test]
fn language_queries_accept_the_original_utf8_and_return_utf16_breaks_without_opening_a_document() {
    let mut h = Host::default();
    let breaks = json!({"op":"wordListBreaks"});
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["wordListBreaks"], true);
    assert_eq!(json(&mut h, json!({"op":"wordListBreaks","scripts":["thai","lao","khmer","myanmar"]}), &[]), json!([]));
    assert_eq!(json(&mut h, breaks.clone(), "📖ทุกๆคน".as_bytes()), json!([6]));
    assert_eq!(json(&mut h, breaks.clone(), "ພາສາລາວ".as_bytes()), json!([4]));
    err(call(&mut h, breaks.clone(), &[0xff]), "configuration");
    err(call(&mut h, json!({"op":"wordListBreaks","scripts":5}), &[]), "configuration");
    err(call(&mut h, json!({"op":"wordListBreaks","scripts":["unknown"]}), &[]), "unsupported");
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open"}), b"An open document.");
    let before = json(&mut h, json!({"op":"compose"}), &[]);
    assert_eq!(json(&mut h, breaks, "xx។ພາສາລາວ".as_bytes()), json!([3, 7]));
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["revision"], before["revision"]);
}

#[test]
fn the_current_editions_names_are_available_to_other_text_measurements() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["citedNames"], true);
    let work = b"---\nreferences:\n  - id: grid\n    type: book\n    title: The grid\n    author:\n      - family: Lupton\n      - literal: Bauhaus Archiv\n    editor:\n      - family: Lupton\n---\n\nLook it up [@grid].";
    for (md, names) in [(work.as_slice(), json!(["Bauhaus Archiv", "Lupton"])), (b"Other book.", json!([]))] {
        json(&mut h, json!({"op":"open","config":{"citations":{"hyphenateNames":false}}}), md);
        json(&mut h, json!({"op":"compose"}), &[]);
        assert_eq!(json(&mut h, json!({"op":"citedNames"}), &[]), names);
        json(&mut h, json!({"op":"closeDocument"}), &[]);
    }
}

#[test]
fn the_viewer_can_read_the_used_exercise_styles_without_laying_out_the_grids_again() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["printedExerciseStyles"], true);
    let mut styles = |text: &str| {
        json(
            &mut h,
            json!({"op":"open","config":{"exerciseStyles":[{"id":"plain"},{"id":"paired"}]}}),
            text.as_bytes(),
        );
        json(&mut h, json!({"op":"compose"}), &[]);
        let names = json(&mut h, json!({"op":"printedExerciseStyles"}), &[])["styles"].clone();
        json(&mut h, json!({"op":"closeDocument"}), &[]);
        names
    };
    let pairs = ":::exercise{type=match style=paired}\nJoin.\n\n- cat -> gato\n- dog -> perro\n:::\n";
    assert_eq!(
        styles(&format!("{pairs}\n{pairs}\n:::exercise{{style=plain}}\nAnswer.\n:::\n")),
        json!(["paired", "plain"])
    );
    assert_eq!(styles(&format!(":::solutions{{scope=book}}\n:::\n\n{pairs}")), json!(["plain", "paired"]));
    assert_eq!(styles(":::solutions\n:::\n"), json!([]));
    assert_eq!(styles(":::exercise{overlay type=gaps}\n- [[a]]\n:::\n"), Value::Null);
    assert_eq!(styles("No exercises."), Value::Null);
}

#[test]
fn diagram_preview_uses_the_book_slot_without_replacing_the_editable_page() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","editing":true}), b"My paragraph.");
    let before = json(&mut h, json!({"op":"compose"}), &[]);
    let page = call(&mut h, json!({"op":"pageTree","page":0}), &[]);
    assert_eq!(page.status, BINARY);
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["diagramPreview"], true);
    let mut command = json!({"op":"diagramPreview","width":120.0,"revision":before["revision"]});
    let resource = json!({"typeId":"figure","caption":"A map","diagram":{"source":"flowchart LR\n A[First] --> B[Second]\n B --> C[Third]", "format":"mermaid","nudge":{"Gone":{"x":1,"y":1}}}});
    let data = resource.to_string();
    let preview = json(&mut h, command.clone(), data.as_bytes());
    assert_eq!(preview["diagram"]["type"], "flowchart");
    assert_eq!(preview["diagram"]["nodes"].as_array().unwrap().len(), 3);
    let width = preview["systems"][0]["system"]["widthPx"].as_f64().unwrap();
    let scale = preview["diagram"]["scale"].as_f64().unwrap();
    assert!(width > 120. && (width * scale - 120.).abs() < 1e-6);
    assert!(
        preview["diagram"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["problem"] == "staleHint" && d["name"] == "Gone")
    );
    command["fit"] = false.into();
    assert_eq!(json(&mut h, command.clone(), data.as_bytes())["diagram"]["scale"], 1.0);
    err(call(&mut h, command.clone(), b"{}"), "configuration");
    command["width"] = 0.into();
    err(call(&mut h, command.clone(), data.as_bytes()), "configuration");
    command["revision"] = (before["revision"].as_u64().unwrap() + 1).into();
    err(call(&mut h, command, data.as_bytes()), "stale-revision");
    assert_eq!(json(&mut h, json!({"op":"summary"}), &[]), before);
    assert_eq!(call(&mut h, json!({"op":"pageTree","page":0}), &[]).bytes, page.bytes);
}

#[test]
fn rejects_stale_edits_and_broken_offsets_without_invalidating_a_snapshot() {
    let mut h = Host::default();
    let src = "One word here.\n\nA naïve example with 🦉.";
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":{"layout":{"layoutType":"single"}}}), src.as_bytes());
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 1);
    let at = src.find('🦉').unwrap();
    let units = src[..at].encode_utf16().count();
    let off = json(&mut h, json!({"op":"offset","chapter":0,"utf16":units}), &[]);
    assert_eq!(off["utf8"], at);
    let error =
        call(&mut h, json!({"op":"edit","chapter":0,"start":units+1,"end":units+2,"unit":"utf16","revision":0}), b"!");
    err(error, "invalid-position");
    let mut edit = json!({"op":"preview","chapter":0,"start":0,"end":3,"unit":"utf16","revision":0});
    assert_eq!(json(&mut h, edit.clone(), b"Two")["block"], json!([0, 0]));
    assert_eq!(json(&mut h, json!({"op":"summary"}), &[])["revision"], 0);
    edit["op"] = json!("edit");
    let reply = json(&mut h, edit.clone(), b"Two");
    assert_eq!(reply["revision"], 1);
    assert_eq!(reply["damage"][0]["block"], json!([0, 0]));
    assert!(reply.get("fragments").is_none());
    err(call(&mut h, edit, b"Bad"), "stale-revision");
    let source = call(&mut h, json!({"op":"source","chapter":0}), &[]);
    assert_eq!(source.status, BINARY);
    assert_eq!(source.bytes, src.replace("One", "Two").as_bytes());
    let saved = call(&mut h, json!({"op":"bundle"}), &[]);
    assert_eq!(saved.status, BINARY);
    let doc = postext_engine::Document::from_bundle(&saved.bytes).unwrap();
    assert_eq!(doc.chapter(0).unwrap().source.text(), src.replace("One", "Two"));
}

#[test]
fn a_family_comes_in_files_split_by_ranges_of_characters() {
    let mut h = Host::default();
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["fontRanges"], true);
    for range in ["U+0000-0061", "U+0062-00FF"] {
        json(&mut h, json!({"op":"font","family":"EB Garamond","weight":400,"unicodeRange":range}), ROMAN);
    }
    err(call(&mut h, json!({"op":"font","family":"EB Garamond","unicodeRange":7}), ROMAN), "configuration");
    json(&mut h, json!({"op":"open","config":{"bodyText":{"hyphenation":{"enabled":false}}}}), b"A bad cab.");
    json(&mut h, json!({"op":"compose"}), &[]);
    let found = json(&mut h, json!({"op":"diagnostics"}), &[]);
    assert!(!found.to_string().contains("missing-glyphs"), "{found}");
}

#[test]
fn page_queries_and_publication_agree_with_the_direct_library() {
    let mut h = Host::default();
    let doc = json(&mut h, json!({"op":"open","kind":"bundle"}), BOOK);
    assert_eq!(doc["chapters"], 2);
    err(call(&mut h, json!({"op":"page","page":0}), &[]), "layout");
    let meta = json(&mut h, json!({"op":"compose"}), &[]);
    assert_eq!(meta["pages"], 2);
    let page = json(&mut h, json!({"op":"page","page":0}), &[]);
    assert!(page["fragments"][0]["lines"][0].get("glyphs").is_none());
    let details = json(&mut h, json!({"op":"line","page":0,"fragment":0,"line":0,"glyphs":true}), &[]);
    assert_eq!(details["text"], "Chapter 1 Dusk");
    assert_eq!(details["glyphCount"], details["glyphs"].as_array().unwrap().len());
    assert_eq!(json(&mut h, json!({"op":"fonts"}), &[]).as_array().unwrap().len(), 3);
    for kind in ["diagnostics", "preflight", "review"] {
        json(&mut h, json!({"op":kind}), &[]);
    }
    #[cfg(feature = "publication")]
    {
        let engine = postext_engine::Engine::new();
        let direct = engine.compose(&engine.open(BOOK).unwrap()).unwrap();
        let bytes = call(&mut h, json!({"op":"export","format":"epub"}), &[]);
        assert_eq!(bytes.status, BINARY);
        assert_eq!(bytes.bytes, direct.export(postext_engine::Format::Epub).unwrap().bytes);
        err(call(&mut h, json!({"op":"export","format":"unknown"}), &[]), "unsupported");
        err(call(&mut h, json!({"op":"export","format":"svg","page":8}), &[]), "invalid-position");
    }
}

#[cfg(not(feature = "publication"))]
#[test]
fn a_layout_session_reports_no_writers_and_keeps_its_tree_after_refusing_an_export() {
    let mut h = Host::default();
    let caps = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert_eq!(caps["formats"], json!([]));
    assert_eq!(caps["manuscriptFormats"], json!([]));
    json(&mut h, json!({"op":"open","kind":"bundle"}), BOOK);
    json(&mut h, json!({"op":"compose"}), &[]);
    let read = json!({"op":"documentTree"});
    let before = call(&mut h, read.clone(), &[]);
    assert_eq!(before.status, BINARY);
    for op in ["export", "exportDiagnostics", "companions", "companion"] {
        err(call(&mut h, json!({"op":op,"format":"epub"}), &[]), "unsupported");
    }
    assert_eq!(call(&mut h, read, &[]).bytes, before.bytes);
}

#[test]
fn virtual_files_and_error_recovery_are_local_to_a_channel() {
    let mut h = Host::default();
    let c = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert_eq!(c["version"], VERSION);
    err(h.call(b"not-json", 8), "configuration");
    err(h.call(b"{}", 300), "invalid-position");
    err(call(&mut h, json!({"op":"open","version":2}), b"text"), "version");
    err(call(&mut h, json!({"op":"file","name":"../root"}), b"bad"), "invalid-path");
    json(&mut h, json!({"op":"file","name":"chapter.md"}), b"Ready.");
    err(call(&mut h, json!({"op":"open","kind":"project"}), &[]), "resource");
    json(
        &mut h,
        json!({"op":"file","name":"preset.json"}),
        br#"{"version":2,"name":"X","id":"x","chapters":[{"file":"chapter.md","title":"Test"}]}"#,
    );
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let doc = json(&mut h, json!({"op":"open","kind":"project"}), &[]);
    assert_eq!(doc["chapters"], 1);
    err(call(&mut h, json!({"op":"font"}), ROMAN), "configuration");
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 1);
    let caret = json(&mut h, json!({"op":"caret","chapter":0,"utf8":1}), &[]);
    let hit = json(&mut h, json!({"op":"hit","page":0,"x":caret["start"][0],"y":caret["start"][1]}), &[]);
    assert_eq!(hit["target"]["kind"], "text");
    let selected = json(
        &mut h,
        json!({"op":"select","selections":[{"anchor":{"chapter":0,"utf8":1},"focus":{"chapter":0,"utf16":5}}]}),
        &[],
    );
    assert_eq!(selected[0]["block"], json!([0, 0]));
    let next = json(&mut h, json!({"op":"move","motion":"next","chapter":0,"utf8":1}), &[]);
    assert_eq!(next["caret"]["offset"]["utf8"], 2);
}

#[test]
fn a_session_opens_another_document_and_keeps_its_fonts() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let preset = br#"{"version":2,"name":"X","id":"x","chapters":[{"file":"a.md","title":""}],
        "config":{"header":{"enabled":true,"elements":[{"id":"t","kind":"text","text":"{title}"}]}}}"#;
    let open = |h: &mut Host, text: &str| {
        json(h, json!({"op":"file","name":"preset.json"}), preset);
        json(h, json!({"op":"file","name":"a.md"}), text.as_bytes());
        json(h, json!({"op":"open","kind":"project","metadata":{"title":"Given","author":"Ada"}}), &[]);
        json(h, json!({"op":"compose"}), &[]);
        let bytes = call(h, json!({"op":"documentTree"}), &[]).bytes;
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let first = open(&mut h, "One.");
    assert!(first.contains("Given") && first.contains("Ada") && first.contains("One."));
    err(call(&mut h, json!({"op":"file","name":"a.md"}), b"Two."), "configuration");
    assert_eq!(json(&mut h, json!({"op":"closeDocument"}), &[]), Value::Null);
    err(call(&mut h, json!({"op":"compose"}), &[]), "configuration");
    let second = open(&mut h, "---\ntitle: Own\n---\n\nTwo.");
    assert!(second.contains("Own") && second.contains("Ada") && second.contains("Two."));
    assert!(!second.contains("Given") && !second.contains("One."));
    json(&mut h, json!({"op":"closeDocument"}), &[]);
    err(call(&mut h, json!({"op":"open","metadata":{}}), b"Text"), "configuration");
}

#[test]
fn a_document_after_others_is_the_same_as_one_alone() {
    let host = || {
        let mut h = Host::default();
        json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
        h
    };
    let tree = |h: &mut Host, (start, size, locale, text): (u32, u32, &str, &str)| {
        let preset = json!({"version":2,"name":"X","id":"x","locale":locale,"chapters":[{"file":"a.md","title":""}],
            "config":{"bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":size,"unit":"pt"}}},"start":{"pages":start}});
        json(h, json!({"op":"file","name":"preset.json"}), preset.to_string().as_bytes());
        json(h, json!({"op":"file","name":"a.md"}), text.as_bytes());
        json(h, json!({"op":"open","kind":"project"}), &[]);
        json(h, json!({"op":"compose"}), &[]);
        let bytes = call(h, json!({"op":"documentTree"}), &[]).bytes;
        json(h, json!({"op":"closeDocument"}), &[]);
        bytes
    };
    let text =
        "# One {#one}\n\nThe office of a difficult, *characteristic* waffle: 1234. See [one](#one).\n\n".repeat(6);
    let mut one = host();
    for document in [
        (0, 10, "en", &*text),
        (4, 10, "en", &*text),
        (4, 10, "en", "Another text of the same book."),
        (4, 13, "en", &*text),
        (4, 13, "es", &*text),
        (0, 10, "en", &*text),
    ] {
        assert!(tree(&mut one, document) == tree(&mut host(), document), "{document:?}");
    }
}

#[test]
fn the_changes_of_a_tree_leave_out_the_pages_that_an_edit_does_not_reach() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let text = ["One page.", "Another page.", "The last page."]
        .map(|t| format!("{t} ").repeat(40))
        .join("\n\n:::pagebreak\n\n");
    json(&mut h, json!({"op":"open"}), text.as_bytes());
    json(&mut h, json!({"op":"compose"}), &[]);
    let read = |h: &mut Host, command: Value| {
        let reply = call(h, command, &[]);
        assert_eq!(reply.status, BINARY);
        reply.bytes
    };
    let whole = read(&mut h, json!({"op":"documentTree"}));
    assert_eq!(read(&mut h, json!({"op":"treeChanges"})), whole);
    let edit = |revision: u64| json!({"op":"edit","chapter":0,"unit":"utf8","start":4,"end":8,"revision":revision});
    let at = json(&mut h, edit(0), b"leaf")["revision"].as_u64().unwrap();
    let changes = read(&mut h, json!({"op":"treeChanges","since":0,"revision":at}));
    let whole = read(&mut h, json!({"op":"documentTree"}));
    assert!(changes.len() * 2 < whole.len(), "{} of {}", changes.len(), whole.len());
    // A reader with another tree has the whole of it.
    assert_eq!(read(&mut h, json!({"op":"treeChanges","since":0})), whole);
    json(&mut h, edit(at), b"page");
    err(call(&mut h, json!({"op":"treeChanges","since":at,"revision":at}), &[]), "stale-revision");
}

#[cfg(feature = "layout-ffi")]
#[test]
fn handles_are_thread_local_single_use_and_never_reopen() {
    use postext_session::{INVALID, ffi::*};
    assert_eq!(px_version(), VERSION);
    let a = px_new();
    assert_ne!(a, 0);
    assert_eq!(px_call(a, 0), INVALID);
    assert!(px_prepare(a, u32::MAX).is_null());
    assert!(!px_prepare(a, 1).is_null());
    assert_eq!(std::thread::spawn(move || px_close(a)).join().unwrap(), 0);
    assert_eq!(px_call(a, 7), FAILURE);
    assert!(px_len(a) > 0 && !px_data(a).is_null());
    assert_eq!(px_call(a, 1), INVALID);
    assert_eq!(px_len(a), 0);
    assert!(px_data(a).is_null());
    assert_eq!(px_close(a), 1);
    assert!(px_prepare(a, 1).is_null());
    let b = px_new();
    assert_ne!(b, a);
    assert_eq!(px_close(b), 1);
}

#[cfg(feature = "publication")]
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

#[cfg(feature = "publication")]
#[test]
fn scholarly_formats_retain_sidecars_across_errors_until_next_publication() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"open"}), BOOK);
    let list = json!({"op":"companions"});
    let asset = json!({"op":"companion","index":0});
    let xml =
        call(&mut h, json!({"op":"export","format":"bits","scholarly":{"version":"2.1","assetDir":"media"}}), b"");
    assert_eq!(xml.status, BINARY);
    assert!(std::str::from_utf8(&xml.bytes).unwrap().contains("dtd-version=\"2.1\""));
    assert_eq!(json(&mut h, list.clone(), b"")[0]["name"], "media/lantern.svg");
    let graphic = call(&mut h, asset.clone(), b"");
    assert_eq!(graphic.status, BINARY);
    assert!(std::str::from_utf8(&graphic.bytes).unwrap().contains("<svg"));
    for settings in [
        json!({"version":"1.4"}),
        json!({"tagSet":"authoring"}),
        json!({"packageName":"article"}),
        json!({"unknown":true}),
        json!({"math":42}),
    ] {
        err(call(&mut h, json!({"op":"export","format":"bits","scholarly":settings}), b""), "configuration");
    }
    assert_eq!(call(&mut h, asset, b"").bytes, graphic.bytes);
    let zip = call(
        &mut h,
        json!({"op":"export","format":"jats","scholarly":{"package":"pmc","profile":"pmc","packageName":"paper"}}),
        b"",
    );
    assert_eq!(zip.status, BINARY);
    assert!(zip.bytes.starts_with(b"PK\x03\x04"));
    assert_eq!(json(&mut h, list, b""), json!([]));
    let findings = json(&mut h, json!({"op":"exportDiagnostics"}), b"");
    assert!(findings.as_array().unwrap().iter().any(|f| f["code"] == "pmcRule"));
}

#[cfg(feature = "publication")]
#[test]
fn csl_policies_are_local_to_a_request() {
    let mut h = Host::default();
    let md = include_bytes!("../../../../packages/postext/src/jats/__fixtures__/article.md");
    json(&mut h, json!({"op":"open"}), md);
    let plain = json!({"op":"export","format":"jats"});
    let first = call(&mut h, plain.clone(), b"");
    assert_eq!(first.status, BINARY);
    let x = call(&mut h, json!({"op":"export","format":"jats","scholarly":{"citationStyle":"configured"}}), b"");
    assert_eq!(x.status, BINARY);
    assert!(std::str::from_utf8(&x.bytes).unwrap().contains("(Viruega &amp; Moral, 2011)</xref>"));
    assert_ne!(x.bytes, first.bytes);
    err(
        call(&mut h, json!({"op":"export","format":"bits","scholarly":{"citationStyle":"made-up"}}), b""),
        "configuration",
    );
    assert_eq!(call(&mut h, plain, b"").bytes, first.bytes);
}

#[test]
#[cfg(feature = "pdf")]
fn native_pdf_is_binary_has_no_external_resources_and_composes_with_delivery_archives() {
    let mut h = Host::default();
    let options = json!({"colorSpace":"grayscale","conformance":["pdfa-2u","pdfua-1"],"pageNegative":false,"viewerActions":false});
    let pdf = json!({"op":"export","format":"pdf","pdf":options});
    let caps = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert!(caps["formats"].as_array().unwrap().iter().any(|k| k == "pdf"));
    assert!(!caps["manuscriptFormats"].as_array().unwrap().iter().any(|k| k == "pdf"));
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":{"page":{"cutLines":true}}}), b"A small book.");
    assert_eq!(call(&mut h, pdf.clone(), &[]).status, FAILURE);
    json(&mut h, json!({"op":"compose"}), &[]);
    let page = json(&mut h, json!({"op":"page","page":0}), &[]);
    assert_ne!(page["bounds"], page["trim"]);
    assert_eq!(page["cropMarks"].as_array().unwrap().len(), 8);
    let first = call(&mut h, pdf.clone(), &[]);
    assert_eq!(first.status, BINARY);
    assert!(first.bytes.starts_with(b"%PDF-1.7"));
    assert!(first.bytes.ends_with(b"%%EOF\n"));
    let c = json!({"op":"export","format":"bits","pdf":options,"scholarly":{"withPdf":true}});
    assert_eq!(call(&mut h, c, &[]).status, BINARY);
    let files = json(&mut h, json!({"op":"companions"}), &[]);
    assert_eq!(files[0]["name"], "book.pdf");
    assert_eq!(call(&mut h, json!({"op":"companion","index":0}), &[]).bytes, first.bytes);
    let c = json!({"op":"export","format":"jats","pdf":options,"scholarly":{"withPdf":true,"package":"meca"}});
    let archive = call(&mut h, c, &[]);
    assert!(archive.bytes.starts_with(b"PK") && archive.bytes.windows(11).any(|s| s == b"article.pdf"));
    assert!(json(&mut h, json!({"op":"companions"}), &[]).as_array().unwrap().is_empty());
    assert_eq!(call(&mut h, pdf, &[]).bytes, first.bytes);
    for o in [json!({"colorSpace":"bad"}), json!({"script":true}), json!({"conformance":4}), json!({"outlines":1})] {
        err(call(&mut h, json!({"op":"export","format":"pdf","pdf":o}), &[]), "configuration");
    }
}

#[cfg(feature = "publication")]
#[test]
fn word_font_permissions_survive_binding_and_composition() {
    for granted in [false, true] {
        let mut h = Host::default();
        json(&mut h, json!({"op":"font","family":"EB Garamond","redistributable":granted}), ROMAN);
        json(&mut h, json!({"op":"open","config":{"layout":{"layoutType":"single"}}}), b"An evening in December.");
        let export = |format: &str, embed: bool| json!({"op":"export","format":format,"embedFonts":embed});
        let flow = call(&mut h, export("docx", true), &[]);
        assert_eq!(flow.status, BINARY);
        json(&mut h, json!({"op":"compose"}), &[]);
        for design in ["docx", "docx-semantic", "docx-facsimile"] {
            for embed in [false, true] {
                let out = call(&mut h, export(design, embed), &[]);
                assert_eq!(out.status, BINARY);
                if design == "docx" && embed {
                    assert_eq!(out.bytes, flow.bytes);
                }
                assert_eq!(out.bytes.windows(6).any(|s| s == b".odttf"), granted && embed && design != "docx-semantic");
            }
        }
    }
}

#[cfg(feature = "publication")]
#[test]
fn word_designs_use_the_current_revision_and_honor_review_privacy() {
    use postext_engine::publication::word::WordDocument;
    let mut h = Host::default();
    let caps = json(&mut h, json!({"op":"capabilities"}), &[]);
    for name in ["docx", "docx-semantic", "docx-facsimile"] {
        assert!(caps["formats"].as_array().unwrap().iter().any(|v| v == name));
        assert_eq!(caps["manuscriptFormats"].as_array().unwrap().iter().any(|v| v == name), name != "docx-facsimile");
    }
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":{"layout":{"layoutType":"single"}}}), b"One leaf.");
    let export = |name| json!({"op":"export","format":name,"word":{"exportId":"review-A"}});
    let flow = call(&mut h, export("docx"), &[]);
    assert_eq!(flow.status, BINARY);
    for name in ["docx", "docx-semantic"] {
        let copy = call(&mut h, export(name), &[]);
        assert_eq!(copy.status, BINARY);
        let doc = WordDocument::open(copy.bytes).unwrap();
        assert_eq!(doc.export_id(), Some("review-A"));
    }
    err(call(&mut h, export("docx-facsimile"), &[]), "layout");
    for word in [json!(false), json!({"includeSource":0}), json!({"includeSouce":false}), json!({"exportId":3})] {
        err(call(&mut h, json!({"op":"export","format":"docx","word":word}), &[]), "configuration");
    }
    err(call(&mut h, json!({"op":"export","format":"docx","includeSource":false}), &[]), "configuration");
    err(call(&mut h, export("bits"), &[]), "configuration");
    json(&mut h, json!({"op":"compose"}), &[]);
    assert_eq!(call(&mut h, export("docx"), &[]).bytes, flow.bytes);
    json(&mut h, json!({"op":"edit","chapter":0,"start":0,"end":3,"unit":"utf8","revision":0}), b"A");
    for name in ["docx", "docx-semantic", "docx-facsimile"] {
        let copy = call(&mut h, export(name), &[]);
        assert_eq!(copy.status, BINARY);
        assert_ne!(copy.bytes, flow.bytes);
        let doc = WordDocument::open(copy.bytes).unwrap();
        assert_eq!(doc.export_id(), Some("review-A"));
        let clean = call(&mut h, json!({"op":"export","format":name,"word":{"includeSource":false}}), &[]);
        assert_eq!(clean.status, BINARY);
        let doc = WordDocument::open(clean.bytes).unwrap();
        assert!(doc.export_id().is_none());
        assert!(doc.template().is_none());
    }
}

#[test]
fn equation_details_preserve_the_document_interval_and_revision() {
    let mut h = Host::default();
    let src = "Été $x^2 + 1$ ici.\n\n$$\\frac{a}{b}\\tag{A}$$";
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":{"layout":{"layoutType":"single"}}}), src.as_bytes());
    json(&mut h, json!({"op":"compose"}), &[]);
    let page = json(&mut h, json!({"op":"page","page":0}), &[]);
    assert!(page["fragments"][0]["lines"][0].get("runs").is_none());
    let detail = json(&mut h, json!({"op":"page","page":0,"glyphs":true}), &[]);
    let line = &detail["fragments"][0]["lines"][0];
    let runs = line["runs"].as_array().unwrap();
    let i = runs.iter().position(|v| v.get("equation").is_some()).expect("inline equation");
    let eq = &runs[i]["equation"];
    assert_eq!(eq["tex"], "x^2 + 1");
    assert_eq!(eq["display"], false);
    assert_eq!(eq["width"], runs[i]["advance"]);
    assert_eq!(eq["source"]["start"], json!({"utf8":6,"utf16":4}));
    assert_eq!(eq["source"]["end"], json!({"utf8":15,"utf16":13}));
    assert_eq!(eq["transform"].as_array().unwrap().len(), 6);
    assert!(eq["viewBox"][2].as_f64().unwrap() > 0.);
    assert!(eq["bounds"][2].as_f64().unwrap() > 0.);
    assert!(eq.get("mathml").is_none());
    let display = &detail["fragments"][1]["lines"][0]["runs"][0]["equation"];
    assert_eq!(display["display"], true);
    assert_eq!(display["labels"], json!(["(A)"]));

    let mut cmd = json!({"op":"equation","page":0,"fragment":0,"line":0,"run":i,"revision":0});
    let mut math = json(&mut h, cmd.clone(), &[]);
    let mathml = math.as_object_mut().unwrap().remove("mathml").unwrap();
    assert!(mathml.as_str().unwrap().contains("<msup>"));
    assert_eq!(&math, eq);
    for invalid in [0, runs.len()] {
        cmd["run"] = json!(invalid);
        err(call(&mut h, cmd.clone(), &[]), "invalid-position");
    }
    cmd["run"] = json!(i);
    let at = src.find("1$").unwrap();
    let change = json!({"op":"edit","chapter":0,"unit":"utf8","start":at,"end":at+1,"revision":0});
    assert_eq!(json(&mut h, change, b"2")["reflow"], "paragraph");
    err(call(&mut h, cmd.clone(), &[]), "stale-revision");
    cmd["revision"] = json!(1);
    let updated = json(&mut h, cmd, &[]);
    assert_eq!(updated["tex"], "x^2 + 2");
    assert_ne!(updated["mathml"], mathml);
    assert_eq!(updated["source"], eq["source"]);
}

#[test]
fn table_projection_retains_source_columns_alignment_and_rules() {
    let mut h = Host::default();
    let src = "| Item | Cost |\n| :--- | ---: |\n| Tea | 12 |";
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open"}), src.as_bytes());
    json(&mut h, json!({"op":"compose"}), &[]);
    let fragment = json(&mut h, json!({"op":"fragment","page":0,"fragment":0}), &[]);
    let o = &fragment["object"];
    assert_eq!(o["kind"], "table");
    assert!(o["rules"]["kind"].is_string());
    assert!(o["strokeWidth"].is_number());
    assert_eq!(o["stroke"].as_array().unwrap().len(), 4);
    for (i, c) in o["cells"].as_array().unwrap().iter().enumerate() {
        assert_eq!(c["sourceColumn"], i % 2);
        assert_eq!(c["alignment"], if i % 2 == 0 { "start" } else { "right" });
        assert_eq!(c.get("image"), Some(&Value::Null));
        let l = &fragment["lines"][c["lines"][0].as_u64().unwrap() as usize];
        assert_eq!(l["cell"], json!([i / 2, i % 2]));
        assert!(l["letterSpacing"].is_number());
    }
}

#[test]
fn retained_archives_have_independent_generations_and_binary_queries() {
    use postext_engine::vdt::compact::{Value as Wire, decode, encode};
    let mut h = Host::default();
    let input = include_bytes!("../../layout/tests/data/edge.pvdt");
    let full = decode(input).unwrap();
    let info = json(&mut h, json!({"op":"openCompact"}), input);
    assert_eq!(info["archive"], 1);
    assert_eq!(info["pages"], 1);
    assert_eq!(info["blocks"], 2);
    assert_eq!(info["checksum"], true);
    assert_eq!(info["stringCount"], 669);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open"}), b"A new source document.");
    let before = json(&mut h, json!({"op":"compose"}), &[]);
    err(call(&mut h, json!({"op":"openCompact"}), b"broken"), "archive");
    err(call(&mut h, json!({"op":"openCompact"}), &encode(&Wire::Null).unwrap()), "archive");
    err(call(&mut h, json!({"op":"compactPage","page":0}), &[]), "configuration");
    err(call(&mut h, json!({"op":"compactPage","archive":1,"page":1}), &[]), "archive");
    err(call(&mut h, json!({"op":"compactBlock","archive":1,"block":0}), b"junk"), "configuration");
    err(call(&mut h, json!({"op":"compactField","archive":1,"field":"missing"}), &[]), "archive");
    assert_eq!(json(&mut h, json!({"op":"compactInfo","archive":1}), &[]), info);
    for (query, want) in [
        (json!({"op":"compactPage","archive":1,"page":0}), &full.get("pages").unwrap().as_array().unwrap()[0]),
        (json!({"op":"compactBlock","archive":1,"block":1}), &full.get("blocks").unwrap().as_array().unwrap()[1]),
        (json!({"op":"compactField","archive":1,"field":"_wire"}), full.get("_wire").unwrap()),
        (json!({"op":"compactDocument","archive":1}), &full),
    ] {
        let reply = call(&mut h, query, &[]);
        assert_eq!(reply.status, BINARY);
        assert!(reply.bytes == encode(want).unwrap());
    }
    assert_eq!(json(&mut h, json!({"op":"openCompact"}), input)["archive"], 2);
    err(call(&mut h, json!({"op":"closeCompact","archive":1}), &[]), "archive");
    assert_eq!(json(&mut h, json!({"op":"compactInfo","archive":2}), &[])["archive"], 2);
    assert_eq!(json(&mut h, json!({"op":"closeCompact","archive":2}), &[]), Value::Null);
    err(call(&mut h, json!({"op":"compactDocument","archive":2}), &[]), "archive");
    let mut unchecked = input.to_vec();
    unchecked[6] = 0;
    unchecked[8..16].fill(0);
    let info = json(&mut h, json!({"op":"openCompact"}), &unchecked);
    assert_eq!(info["archive"], 3);
    assert_eq!(info["checksum"], false);
    for _ in 0..2 {
        let mut reply = call(&mut h, json!({"op":"compactDocument","archive":3}), &[]);
        assert_eq!(reply.status, BINARY);
        assert!(reply.bytes == input);
        reply.bytes.fill(0);
    }
    assert_eq!(json(&mut h, json!({"op":"compactInfo","archive":3}), &[]), info);
    assert_eq!(json(&mut h, json!({"op":"summary"}), &[]), before);
}

#[cfg(feature = "publication")]
#[test]
fn idml_uses_a_snapshot_and_exposes_only_opted_in_font_companions() {
    use postext_engine::publication::idml::Document;
    let mut h = Host::default();
    let caps = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert!(caps["formats"].as_array().unwrap().iter().any(|v| v == "idml"));
    assert!(!caps["manuscriptFormats"].as_array().unwrap().iter().any(|v| v == "idml"));
    json(&mut h, json!({"op":"font","family":"EB Garamond","redistributable":true}), ROMAN);
    json(&mut h, json!({"op":"open","config":{"layout":{"layoutType":"single"}}}), b"A book.\n\nA second leaf.");
    let export = json!({"op":"export","format":"idml"});
    err(call(&mut h, export.clone(), &[]), "layout");
    json(&mut h, json!({"op":"compose"}), &[]);
    let first = call(&mut h, export.clone(), &[]);
    assert_eq!(first.status, BINARY);
    let doc = Document::read(&first.bytes).unwrap();
    assert_eq!(doc.layout.pages().count(), 1);
    let companions = json!({"op":"companions"});
    assert_eq!(json(&mut h, companions.clone(), &[]), json!([]));
    let req = json!({"op":"export","format":"idml","embedFonts":true,"idml":{
        "images":"link","text":"frames","lineBreaks":"reflow","spreads":"single",
        "originals":true,"inlineObjects":true,"forms":true,"styleNames":{"body":"Novel"}
    }});
    let next = call(&mut h, req.clone(), &[]);
    assert_eq!(next.status, BINARY);
    assert_ne!(first.bytes, next.bytes);
    assert_eq!(next.bytes, call(&mut h, req, &[]).bytes);
    let files = json(&mut h, companions.clone(), &[]);
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert!(files[0]["name"].as_str().unwrap().starts_with("Document fonts/"));
    let font = call(&mut h, json!({"op":"companion","index":0}), &[]);
    assert_eq!(font.bytes, ROMAN);
    for value in [
        json!(false),
        json!({"frames":true}),
        json!({"images":"linked"}),
        json!({"lineBreaks":4}),
        json!({"forms":1}),
        json!({"text":"x"}),
        json!({"spreads":"half"}),
        json!({"styleNames":{"body":false}}),
    ] {
        err(call(&mut h, json!({"op":"export","format":"idml","idml":value}), &[]), "configuration");
    }
    err(call(&mut h, json!({"op":"export","format":"epub","idml":{}}), &[]), "configuration");
    err(call(&mut h, json!({"op":"export","format":"idml","images":"link"}), &[]), "configuration");
    assert_eq!(files, json(&mut h, companions.clone(), &[]));
    json(&mut h, json!({"op":"edit","revision":0,"chapter":0,"start":0,"end":1,"unit":"utf8"}), b"The");
    assert_eq!(json(&mut h, companions, &[]), json!([]));
    let edited = call(&mut h, export, &[]);
    assert_eq!(edited.status, BINARY);
    assert_ne!(edited.bytes, first.bytes);
    assert!(Document::read(&edited.bytes).unwrap().stories.values().any(|s| s.plain_text().contains("The book.")));
}

#[cfg(feature = "idml-import")]
#[test]
fn idml_is_an_explicit_transaction_and_staged_files_survive_failed_opens() {
    const STORY: &[u8] = include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/book-flow.idml");
    const SEA: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/sea.png");
    let mut h = Host::default();
    let caps = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert_eq!(caps["idmlImport"], true);
    let list = json(&mut h, json!({"op":"idmlMembers"}), STORY);
    assert_eq!(list["documents"], json!([""]));
    json(&mut h, json!({"op":"font","family":"Georgia"}), ROMAN);
    json(&mut h, json!({"op":"file","name":"links/sea.png"}), SEA);
    let request = json!({"op":"open","kind":"idml","layout":"flow","conditions":"when","name":"Keeper","locale":"en"});
    for (field, v) in [
        ("layout", json!("book")),
        ("document", json!("x")),
        ("masters", json!(0)),
        ("extra", json!(false)),
        ("maxPasses", json!(0)),
    ] {
        let mut bad = request.clone();
        bad[field] = v;
        err(call(&mut h, bad, STORY), "configuration");
    }
    err(call(&mut h, request.clone(), b"invalid"), "archive");
    let info = json(&mut h, request.clone(), STORY);
    assert_eq!(info["name"], "Keeper");
    assert_eq!(info["locale"], "en");
    assert_eq!(info["chapters"], 6);
    assert_eq!(info["idml"]["layout"], "flow");
    assert_eq!(info["idml"]["missingLinks"].as_array().unwrap().len(), 1);
    assert_eq!(info["idml"]["missingLinks"][0]["name"], "lamp.png");
    err(call(&mut h, request, STORY), "configuration");
    let result = call(&mut h, json!({"op":"bundle"}), &[]);
    assert_eq!(result.status, BINARY);
    let book = postext_engine::Document::from_bundle(&result.bytes).unwrap();
    assert_eq!(&*book.file("resources/sea.png").unwrap(), SEA);
    let layout = json(&mut h, json!({"op":"compose"}), &[]);
    assert!(layout["pages"].as_u64().unwrap() > 0);
    assert_eq!(json(&mut h, json!({"op":"idmlMembers"}), STORY), list);
    assert_eq!(json(&mut h, json!({"op":"summary"}), &[]), layout);
}
#[cfg(feature = "idml-import")]
#[test]
fn idml_open_rejects_an_ambiguous_staged_project() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"file","name":"preset.json"}), b"{}");
    err(call(&mut h, json!({"op":"open","kind":"idml"}), BOOK), "invalid-path");
}
#[cfg(not(feature = "idml-import"))]
#[test]
fn idml_admission_is_optional() {
    let mut h = Host::default();
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["idmlImport"], false);
    err(call(&mut h, json!({"op":"idmlMembers"}), BOOK), "unsupported");
    err(call(&mut h, json!({"op":"open","kind":"idml"}), BOOK), "unsupported");
    assert_eq!(json(&mut h, json!({"op":"open"}), BOOK)["chapters"], 2);
}

#[test]
fn selected_ink_on_the_facing_page_preserves_the_owner_address() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let source = "::::page{template=p spread}\n:::frame{slot=band}\nA line on both pages.\n:::\n::::";
    let at = source.find("A line").unwrap();
    let px = |n: usize| json!({"unit":"px","value":n});
    let config = json!({
    "page":{"width":px(1000),"height":px(1400)},"layout":{"layoutType":"single"},
    "header":{"elements":[]},"footer":{"elements":[]},
    "bodyText":{"textAlign":"center","fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),"firstLineIndent":px(0)},
    "pageTemplates":[{"id":"p","spread":true,"area":"trim","frames":[{
        "name":"band","width":px(600),"height":px(189),"crossGutter":true,
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(700),"y":px(113)}}
    }]}]});
    json(&mut h, json!({"op":"open","config":config}), source.as_bytes());
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 3);
    let areas = json(
        &mut h,
        json!({"op":"select","fromPage":2,"toPage":3,"selections":[{
            "anchor":{"chapter":0,"utf8":at},"focus":{"chapter":0,"utf8":at+21}
        }]}),
        &[],
    );
    assert_eq!(areas[0]["page"], 2, "{areas}");
    assert_eq!(areas[0]["ownerPage"], 1);
    let r = &areas[0]["bounds"];
    let mid = |i: usize| r[i].as_f64().unwrap() + r[i + 2].as_f64().unwrap() / 2.;
    let hit = json(&mut h, json!({"op":"hit","page":2,"x":mid(0),"y":mid(1)}), &[]);
    assert_eq!(hit["page"], 2);
    assert_eq!(hit["ownerPage"], 1);
    assert_eq!(hit["target"]["caret"]["page"], 1);
    assert_eq!(hit["fragment"], areas[0]["fragment"]);
    let owner = json(&mut h, json!({"op":"page","page":1,"glyphs":true}), &[]);
    let copy = json(&mut h, json!({"op":"page","page":2}), &[]);
    let a = &owner["composed"];
    let b = &copy["composed"];
    assert_eq!(a["template"], "p");
    assert_eq!(a["configPath"], "/pageTemplates/0");
    assert_eq!(a["attrSources"]["template"]["end"]["utf8"], source.find("p spread").unwrap() + 1);
    assert_eq!(a["source"]["end"]["utf8"], source.len());
    assert_eq!(a["paintOrder"], json!([0]));
    assert_eq!(a["readingOrder"], json!([0]));
    assert_eq!(a["half"], 0);
    assert_eq!(a["facingPage"], 2);
    assert_eq!(b["facingPage"], 1);
    assert_eq!(b["half"], 1);
    let frame = &a["frames"][0];
    let repeat = &b["frames"][0];
    assert_eq!(frame["configPath"], "/pageTemplates/0/frames/0");
    assert_eq!(frame["fragments"], json!([0, 1]));
    assert_eq!(repeat["columns"], json!([0, 1]));
    assert_eq!(repeat["fragments"], frame["fragments"]);
    assert_eq!(repeat["source"], frame["source"]);
    assert_eq!(frame["ownerPage"], 1);
    assert_eq!(repeat["ownerPage"], 1);
    assert_eq!(repeat["offset"], json!([-1000., 0.]));
    assert_eq!(repeat["bounds"][0], -300.);
    assert_eq!(frame["bounds"][0], 700.);
    assert!(owner["fragments"][0]["lines"][0]["glyphs"].as_array().unwrap().len() > 10);
    assert_eq!(copy["fragments"], json!([]));
    let blank = json(&mut h, json!({"op":"page","page":0}), &[]);
    assert!(blank.get("composed").is_none());
}

#[test]
fn task_geometry_is_available_without_a_glyph_dump_and_tracks_edits() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(
        &mut h,
        json!({"op":"open","config":{
            "layout":{"layoutType":"single"},
            "unorderedLists":{"fontWeight":700,"color":{"model":"hex","hex":"#234896"}}
        }}),
        b"- [ ] Check the tide",
    );
    json(&mut h, json!({"op":"compose"}), &[]);
    let page = json(&mut h, json!({"op":"page","page":0}), &[]);
    let lines = page["fragments"][0]["lines"].as_array().unwrap();
    let marker = lines.iter().position(|v| v["role"] == "marker").unwrap();
    assert!(lines.iter().filter(|v| v["role"] == "body").all(|v| v.get("taskBox").is_none()));
    let m = &lines[marker];
    assert!(m.get("runs").is_none());
    assert_eq!(m["text"], "☐");
    assert_eq!(m["glyphCount"], 0);
    let task = &m["taskBox"];
    assert_eq!(task["checked"], false);
    assert_eq!(task["color"], json!([35, 72, 150, 255]));
    assert_eq!(task["tick"], Value::Null);
    let x = task["bounds"][0].as_f64().unwrap();
    let width = task["bounds"][2].as_f64().unwrap();
    assert!((task["stroke"].as_f64().unwrap() - width * 0.1).abs() < 1e-6);
    assert!((task["outline"][0].as_f64().unwrap() - x - width * 0.05).abs() < 1e-6);
    json(&mut h, json!({"op":"edit","revision":0,"chapter":0,"start":3,"end":4,"unit":"utf16"}), b"x");
    let line = json(&mut h, json!({"op":"line","page":0,"fragment":0,"line":marker,"glyphs":true}), &[]);
    assert_eq!(line["glyphs"], json!([]));
    assert_eq!(line["text"], "☑");
    assert_eq!(line["taskBox"]["checked"], true);
    assert_eq!(line["taskBox"]["bounds"], task["bounds"]);
    let tick = line["taskBox"]["tick"].as_array().unwrap();
    assert_eq!(tick.len(), 3);
    assert!((tick[2][0].as_f64().unwrap() - x - width * 0.78).abs() < 1e-6);
}

#[test]
fn the_page_query_does_not_copy_the_unplaced_suffix() {
    let px = |n: i32| json!({"unit":"px","value":n});
    let settings = json!({
        "pageTemplates":[{"id":"p","groups":[{"modules":true,"kind":"stack","name":"cards","gap":px(18),
            "overflow":{"continueIn":"next-page"},
            "placement":{"anchor":{"to":"container","edge":"top-left"},
                "size":{"width":px(410),"height":px(21)}}}]},
            {"id":"card","role":"module","frames":[{"name":"body"}]}],
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(26),"lineHeight":px(32)}
    });
    let count = 16;
    let mut src = String::from("::::page{template=p}\n");
    for i in 1..=count {
        src.push_str(&format!(
            ":::module{{template=card tab=\"Tree 🌲 {i}\"}}\n:::frame{{slot=body}}\nRiver.\n:::\n:::\n\n"
        ));
    }
    src.push_str("::::");
    let mut h = Host::default();
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["composedModules"], true);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":settings}), src.as_bytes());
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], count);
    let query = json!({"op":"module","name":"card[16]","page":0,"revision":0});
    let pending = json(&mut h, query.clone(), &[]);
    assert_eq!(pending["attrs"]["tab"], "Tree 🌲 16");
    assert!(pending["rect"].is_null() && pending["flowRect"].is_null());
    for page in 0..count {
        let reply = call(&mut h, json!({"op":"page","page":page}), &[]);
        assert_eq!(reply.status, JSON);
        let data: Value = serde_json::from_slice(&reply.bytes).unwrap();
        let sheet = &data["composed"];
        assert_eq!(sheet["pendingModules"], count - page - 1);
        let rows = sheet["modules"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0]["rect"].is_array());
        let target = json(&mut h, json!({"op":"module","page":page,"name":"card[16]"}), &[]);
        if page + 1 == count {
            assert_eq!(target, rows[0]);
            assert_eq!(target["attrSources"], pending["attrSources"]);
        } else {
            assert_eq!(target, pending);
        }
    }
    assert!(json(&mut h, json!({"op":"module","page":1,"name":"card[1]"}), &[]).is_null());
    err(call(&mut h, json!({"op":"module","page":count,"name":"card[16]"}), &[]), "invalid-position");
    let at = src.find("Tree 🌲 16").unwrap();
    json(&mut h, json!({"op":"edit","chapter":0,"start":at,"end":at+4,"revision":0,"unit":"utf8"}), b"Pine");
    err(call(&mut h, query, &[]), "stale-revision");
    let updated = json(&mut h, json!({"op":"module","page":0,"name":"card[16]","revision":1}), &[]);
    assert_eq!(updated["attrs"]["tab"], "Pine 🌲 16");
}

#[test]
fn contents_rows_expose_both_source_addresses_and_the_painted_destination() {
    let mut h = Host::default();
    let source = ":::toc{levels=\"1,2\"}\n\n:::pagebreak\n\n# Dawn\n\n## Café";
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["contentsEntries"], true);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(
        &mut h,
        json!({"op":"open","config":{"layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]}}}),
        source.as_bytes(),
    );
    json(&mut h, json!({"op":"compose"}), &[]);
    let req = json!({"op":"fragment","page":0,"fragment":1,"glyphs":true});
    let row = json(&mut h, req.clone(), &[]);
    assert_eq!(row["generated"]["kind"], "contents");
    assert_eq!(row["generated"]["ordinal"], 1);
    assert_eq!(row["source"]["start"]["utf8"], 0);
    let entry = &row["contents"];
    assert_eq!(entry["level"], 2);
    assert_eq!(entry["title"], "Café");
    assert_eq!(entry["source"]["start"]["utf8"], source.find("##").unwrap());
    assert_eq!(entry["source"]["end"]["utf8"], source.len());
    assert_eq!(entry["source"]["end"]["utf16"], source.encode_utf16().count());
    let dest = &entry["destination"];
    let head = json(&mut h, json!({"op":"fragment","page":dest["page"],"fragment":dest["fragment"]}), &[]);
    assert_eq!(head["role"], "heading");
    assert_eq!(entry["target"], head["block"]);
    assert_eq!(entry["source"], head["source"]);
    assert_eq!(dest["block"], head["block"]);
    assert!(head.get("contents").is_none());
    let run = row["lines"][0]["runs"].as_array().unwrap().iter().find(|r| r["leader"] == true).unwrap();
    assert_eq!(run["bytes"][0], run["bytes"][1]);
    let read = json(&mut h, json!({"op":"fragment","page":0,"fragment":1}), &[]);
    assert_eq!(&read["contents"], entry);
    assert!(read["lines"][0].get("glyphs").is_none());
    let at = source.find("Café").unwrap();
    json(&mut h, json!({"op":"edit","chapter":0,"start":at,"end":source.len(),"unit":"utf8","revision":0}), b"Brook");
    let changed = json(&mut h, req, &[]);
    assert_eq!(changed["contents"]["title"], "Brook");
    assert_eq!(changed["contents"]["target"], entry["target"]);
}

#[test]
fn panel_metrics_are_fitted_once_and_the_source_can_be_a_style_default() {
    fn sheet(height: i32) -> (Host, Value) {
        let px = |n: i32| json!({"unit":"px","value":n});
        let config = json!({
            "bodyText":{"fontFamily":"EB Garamond","fontSize":px(30),"lineHeight":px(42)},
            "pageTemplates":[{"id":"p","frames":[{"name":"body","style":"p","width":px(536),
                "height":px(height),"fit":{"minScale":0.65}}]}],
            "calloutStyles":[{"id":"p","label":{"fontSize":px(24),"height":px(40),"paddingX":px(14),"offset":px(32)},
                "title":"A title","titleStyle":{"fontFamily":"EB Garamond","fontWeight":400,
                    "fontSize":px(27),"lineHeight":px(34),"gap":px(12),"letterSpacing":{"unit":"px","value":1.25}}}]
        });
        let mut h = Host::default();
        assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["frameText"], true);
        json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
        let src=b"::::page{template=p}\n:::frame{slot=body label=\"Lake\"}\nWater moves between green stones and trees. Across the river lies the village.\n:::\n::::";
        json(&mut h, json!({"op":"open","config":config}), src);
        assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 1);
        let page = json(&mut h, json!({"op":"page","page":0,"glyphs":true}), &[]);
        (h, page["composed"]["frames"][0].clone())
    }
    let (mut h, f) = sheet(140);
    let (_, full) = sheet(600);
    let n = |v: &Value| v.as_f64().unwrap();
    let scale = n(&f["scale"]);
    assert_eq!(scale, 0.65);
    assert_eq!(full["scale"], 1.);
    let check = |a: &Value, b: &Value| assert!((n(a) - scale * n(b)).abs() < 1e-8, "{a} vs {b}");
    for (field, at) in [("title", "/panel/title/0"), ("label", "/panel/label")] {
        let a = f.pointer(at).unwrap();
        let b = full.pointer(at).unwrap();
        for key in ["advance", "letterSpacing", "tracking"] {
            check(&a[key], &b[key]);
        }
        for key in ["text", "glyphCount", "writing", "rtl", "spaceRatio"] {
            assert_eq!(a[key], b[key]);
        }
        for (i, g) in a["glyphs"].as_array().unwrap().iter().enumerate() {
            let v = &b["glyphs"][i];
            for j in 0..5 {
                assert_eq!(g[j], v[j]);
            }
            for j in 5..9 {
                check(&g[j], &v[j]);
            }
        }
        for (i, r) in a["runs"].as_array().unwrap().iter().enumerate() {
            let v = &b["runs"][i];
            for key in ["scale", "bytes", "glyphs", "rotation", "level"] {
                assert_eq!(r[key], v[key]);
            }
            for key in ["start", "advance", "size"] {
                check(&r[key], &v[key]);
            }
            if !v["ink"].is_null() {
                for j in 0..4 {
                    check(&r["ink"][j], &v["ink"][j]);
                }
            }
        }
        let x = n(&a["origin"][0]) + n(&a["advance"]) / 2.;
        let y = n(&a["origin"][1]) + n(&a["bounds"][3]) / 2.;
        let request = json!({"op":"frameTextAt","page":0,"name":"body","x":x,"y":y,"revision":0});
        let hit = json(&mut h, request, &[]);
        assert_eq!(hit["field"], field);
        assert_eq!(hit["line"], 0);
        if field == "label" {
            assert_eq!(hit["source"]["start"]["utf8"], 47);
            assert_eq!(hit["source"]["end"]["utf16"], 51);
        } else {
            assert_eq!(hit["source"], Value::Null);
        }
        for i in 0..4 {
            assert!((n(&hit["bounds"][i]) - n(&a["bounds"][i])).abs() < 1e-8);
        }
    }
    let mut req = json!({"op":"frameTextAt","page":0,"name":"body","x":0,"y":0});
    assert_eq!(json(&mut h, req.clone(), &[]), Value::Null);
    req["page"] = 1.into();
    err(call(&mut h, req.clone(), &[]), "invalid-position");
    req["page"] = 0.into();
    req["revision"] = 1.into();
    err(call(&mut h, req, &[]), "stale-revision");
}

#[test]
fn opening_references_real_lines_and_preview_is_independent() {
    let source = ":::paragraphs{style=first}\n“Été enfin. A parked train was waiting for us by the great river in the valley.\n:::\n\nPlain.";
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["paragraphOpenings"], true);
    let config = json!({
        "bodyText":{"fontFamily":"EB Garamond"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "paragraphStyles":[{"id":"first","dropCap":{"lines":2,"punctuation":"hang"}}]
    });
    let open = json!({"op":"open","config":config,"fontFallback":"declared"});
    for bad in [Value::Null, json!(false), json!("unknown")] {
        let mut req = open.clone();
        req["fontFallback"] = bad;
        err(call(&mut h, req, source.as_bytes()), "configuration");
    }
    json(&mut h, open, source.as_bytes());
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 1);
    let page = json(&mut h, json!({"op":"page","page":0}), &[]);
    let fragments = page["fragments"].as_array().unwrap();
    let i = fragments.iter().position(|f| f.get("opening").is_some()).unwrap();
    let req = json!({"op":"opening","page":0,"fragment":i,"revision":0});
    let before = json(&mut h, req.clone(), &[]);
    let f = &fragments[i];
    assert_eq!(before, f["opening"]);
    let cap = &before["initial"];
    for (field, role, text) in [("letter", "initial", "É"), ("hanging", "hanging", "“")] {
        let index = cap[field].as_u64().unwrap() as usize;
        let line = &f["lines"][index];
        assert_eq!(line["role"], role);
        assert_eq!(line["text"], text);
        assert!(line.get("glyphs").is_none());
        let reference = json!({"op":"line","page":0,"fragment":i,"line":index,"glyphs":true});
        let detail = json(&mut h, reference, &[]);
        assert_eq!(detail["role"], role);
        assert!(!detail["glyphs"].as_array().unwrap().is_empty());
        let span = &detail["source"];
        let at = source.find(text).unwrap();
        assert_eq!(span["start"]["utf8"], at);
        assert_eq!(span["end"]["utf16"], source[..at + text.len()].encode_utf16().count());
    }
    assert_eq!(cap["word"], "“Été");
    assert_eq!(cap["source"]["start"]["utf8"], source.find('“').unwrap());
    assert_eq!(cap["source"]["end"]["utf8"], source.find('É').unwrap() + 2);
    let plain = json!({"op":"opening","page":0,"fragment":fragments.len()-1});
    assert_eq!(json(&mut h, plain, &[]), Value::Null);
    err(call(&mut h, json!({"op":"opening","page":0,"fragment":fragments.len()}), &[]), "invalid-position");
    let start = source.find('É').unwrap();
    let mut edit = json!({"op":"preview","chapter":0,"revision":0,"unit":"utf8","start":start,"end":start+2});
    let preview = json(&mut h, edit.clone(), b"W");
    let predicted = &preview["opening"]["initial"];
    assert_eq!(predicted["letter"]["text"], "W");
    assert_eq!(predicted["hanging"]["text"], "“");
    assert_eq!(predicted["source"], Value::Null);
    assert_eq!(json(&mut h, req.clone(), &[]), before);
    edit["op"] = json!("edit");
    json(&mut h, edit, b"W");
    err(call(&mut h, req, &[]), "stale-revision");
    let changed = json(&mut h, json!({"op":"opening","page":0,"fragment":i,"revision":1}), &[]);
    assert_eq!(changed["initial"]["word"], predicted["word"]);
    assert_eq!(changed["initial"]["source"]["end"]["utf8"], start + 1);
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn the_host_owns_a_registered_family_across_opens() {
    let mut h = Host::default();
    let open = json!({"op":"open","bundledFallbacks":true,"fontMatching":"css"});
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["bundledFallbacks"], true);
    json(&mut h, open.clone(), b"Title.");
    json(&mut h, json!({"op":"compose"}), &[]);
    let fonts = json(&mut h, json!({"op":"fonts"}), &[]);
    assert!(fonts.as_array().unwrap().iter().filter(|f| f["family"] == "EB Garamond").count() > 1);
    json(&mut h, json!({"op":"closeDocument"}), &[]);
    let family = "eb garamond";
    assert_eq!(json(&mut h, json!({"op":"font","family":family}), ROMAN), 0);
    json(&mut h, open, b"Title.");
    json(&mut h, json!({"op":"compose"}), &[]);
    let fonts = json(&mut h, json!({"op":"fonts"}), &[]);
    let all = fonts.as_array().unwrap();
    assert_eq!(all[0]["family"], family);
    assert!(!all.iter().any(|f| f["family"] == "EB Garamond"));
    assert!(all.iter().any(|f| f["family"] == "Open Sans"));
    json(&mut h, json!({"op":"closeDocument"}), &[]);
    json(&mut h, json!({"op":"open"}), b"Title.");
    json(&mut h, json!({"op":"compose"}), &[]);
    assert_eq!(json(&mut h, json!({"op":"fonts"}), &[]).as_array().unwrap().len(), 1);
}

#[test]
fn open_selects_fallback_without_losing_font_registrations() {
    for mode in [None, Some("registered"), Some("requested"), Some("declared")] {
        let mut h = Host::default();
        json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
        let mut open = json!({"op":"open","config":{"bodyText":{"fontFamily":"Missing"},
            "header":{"elements":[]},"footer":{"elements":[]}}});
        if let Some(policy) = mode {
            open["fontFallback"] = json!(policy);
        }
        json(&mut h, open, b"Station.");
        let req = json!({"op":"compose"});
        if mode == Some("declared") {
            err(call(&mut h, req, &[]), "missing-font");
        } else {
            assert_eq!(json(&mut h, req, &[])["pages"], 1);
        }
    }
}

#[test]
fn field_details_are_opt_in_and_follow_the_committed_revision() {
    let mut h = Host::default();
    let source = "Café :tab{at=12em leader=.} 5\n\nPlain.";
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["tabStops"], true);
    let config = json!({"bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":16,"unit":"px"}},
        "header":{"elements":[]},"footer":{"elements":[]}});
    json(&mut h, json!({"op":"open","config":config}), source.as_bytes());
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 1);
    let mut req = json!({"op":"tabs","page":0,"fragment":0,"line":0,"revision":0});
    let original = json(&mut h, req.clone(), &[]);
    assert_eq!(original.as_array().unwrap().len(), 1);
    assert_eq!(original[0]["leader"]["kind"], "text");
    assert_eq!(original[0]["source"]["start"], json!({"utf8":6,"utf16":5}));
    let mut line = req.clone();
    line["op"] = json!("line");
    assert!(json(&mut h, line.clone(), &[]).get("tabs").is_none());
    line["glyphs"] = true.into();
    assert_eq!(json(&mut h, line, &[])["tabs"], original);
    req["line"] = 1.into();
    err(call(&mut h, req.clone(), &[]), "invalid-position");
    req["line"] = 0.into();
    req["fragment"] = 1.into();
    assert_eq!(json(&mut h, req.clone(), &[]), json!([]));
    req["fragment"] = 0.into();
    let start = source.find("12em").unwrap();
    let mut edit = json!({"op":"preview","chapter":0,"start":start,"end":start+4,"unit":"utf8","revision":0});
    let preview = json(&mut h, edit.clone(), b"160px");
    let tab = &preview["lines"][0]["tabs"][0];
    assert_eq!(tab["at"], 160.);
    assert_eq!(tab.get("source"), Some(&Value::Null));
    assert_eq!(json(&mut h, req.clone(), &[]), original);
    edit["op"] = json!("edit");
    json(&mut h, edit, b"160px");
    err(call(&mut h, req.clone(), &[]), "stale-revision");
    req["revision"] = 1.into();
    let after = json(&mut h, req, &[]);
    assert_eq!(after[0]["at"], tab["at"]);
    assert_eq!(after[0]["leader"], tab["leader"]);
    assert_eq!(after[0]["source"]["end"]["utf8"], source.find('}').unwrap() + 2);
}

#[test]
fn pronunciations_have_separate_source_and_glyph_coordinates() {
    const JP: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    let book: Value = serde_json::from_str(include_str!("../../../migration/reading-book.json")).unwrap();
    let raw = "私の{先生|せん|せい}は本を見た。\n\n本。";
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let mut h = Host::default();
        assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["rubyReadings"], true);
        json(&mut h, json!({"op":"font","family":"Noto Serif JP"}), JP);
        let mut config = book["config"].clone();
        config["layout"]["writingMode"] = mode.into();
        json(&mut h, json!({"op":"open","locale":"ja","config":config}), raw.as_bytes());
        assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 1);
        let mut request = json!({"op":"readings","page":0,"fragment":0,"line":0,"revision":0});
        let before = json(&mut h, request.clone(), &[]);
        assert_eq!(before.as_array().unwrap().len(), 2);
        let a = &before[0];
        assert_eq!(a["text"], "せん");
        assert_eq!(a["base"], json!([2, 3]));
        assert_eq!(a["source"]["start"], json!({"utf8":7,"utf16":3}));
        assert_eq!(a["source"]["end"], json!({"utf8":10,"utf16":4}));
        assert_eq!(a["id"], before[1]["id"]);
        assert_eq!(a["parts"][0]["glyphs"][0][1], 0);
        assert_eq!(a["parts"][0]["runs"][0]["color"], json!([128, 39, 66, 255]));
        let mut line = request.clone();
        line["op"] = "line".into();
        assert!(json(&mut h, line.clone(), &[]).get("readings").is_none());
        line["glyphs"] = true.into();
        let data = json(&mut h, line, &[]);
        assert_eq!(data["readings"], before);
        let owners =
            data["runs"].as_array().unwrap().iter().filter_map(|r| r["readingIndex"].as_u64()).collect::<Vec<_>>();
        assert_eq!(owners, [0, 1]);
        request["fragment"] = 1.into();
        assert_eq!(json(&mut h, request.clone(), &[]), json!([]));
        request["line"] = 999.into();
        err(call(&mut h, request.clone(), &[]), "invalid-position");
        request["fragment"] = 0.into();
        request["line"] = 0.into();
        let start = raw.find("せん").unwrap();
        let mut op =
            json!({"op":"preview","chapter":0,"revision":0,"unit":"utf8","start":start,"end":start+"せん".len()});
        let preview = json(&mut h, op.clone(), "せ".as_bytes());
        assert_eq!(preview["preservesFlow"], true);
        let r = &preview["lines"][0]["readings"][0];
        assert_eq!(r["text"], "せ");
        assert_eq!(r.get("source"), Some(&Value::Null));
        assert_eq!(json(&mut h, request.clone(), &[]), before);
        op["op"] = "edit".into();
        assert_eq!(json(&mut h, op, "せ".as_bytes())["reflow"], "paragraph");
        err(call(&mut h, request.clone(), &[]), "stale-revision");
        request["revision"] = 1.into();
        let after = json(&mut h, request, &[]);
        assert_eq!(after[0]["parts"], r["parts"]);
        assert_eq!(after[0]["source"], a["source"]);
    }
}

#[cfg(any(feature = "web", feature = "publication"))]
#[path = "protocol/braille.rs"]
mod braille;
#[path = "protocol/columns.rs"]
mod columns;
#[path = "protocol/content.rs"]
mod content;
#[path = "protocol/divisions.rs"]
mod divisions;
#[path = "protocol/places.rs"]
mod places;
#[path = "protocol/predictions.rs"]
mod predictions;
#[cfg(feature = "publication")]
#[path = "protocol/scholarly.rs"]
mod scholarly;
#[path = "protocol/scores.rs"]
mod scores;
#[path = "protocol/trees.rs"]
mod trees;
#[cfg(feature = "publication")]
#[path = "protocol/word.rs"]
mod word;

#[test]
fn standalone_key_review_does_not_replace_the_open_document_or_require_fonts() {
    let mut h = Host::default();
    let config = json!({"bodyText":{"fontSzie":19}});
    let review = json!({"op":"unknownConfigKeys","config":config});
    let findings = json!([{"path":"bodyText.fontSzie","key":"fontSzie","suggestion":"fontSize"}]);
    let current = json!({"op":"unknownConfigKeys","revision":0});
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), b"")["unknownConfigKeys"], true);
    assert_eq!(json(&mut h, review.clone(), b""), findings);
    err(call(&mut h, current.clone(), b""), "configuration");
    err(call(&mut h, json!({"op":"unknownConfigKeys","config":[]}), b""), "configuration");
    err(call(&mut h, json!({"op":"unknownConfigKeys","config":{},"revision":0}), b""), "configuration");
    err(call(&mut h, review.clone(), b"unexpected"), "configuration");
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":config}), b"Text.");
    assert_eq!(json(&mut h, current.clone(), b""), findings);
    assert_eq!(json(&mut h, json!({"op":"unknownConfigKeys","config":{}}), b""), json!([]));
    assert_eq!(json(&mut h, json!({"op":"compose"}), b"")["diagnostics"], 1);
    let diagnostics = json(&mut h, json!({"op":"diagnostics"}), b"");
    assert_eq!(diagnostics[0]["code"], "unknownConfigKey");
    assert_eq!(diagnostics[0]["severity"], "warning");
    assert_eq!(diagnostics[0]["source"], Value::Null);
    json(&mut h, json!({"op":"edit","chapter":0,"start":0,"end":1,"unit":"utf8","revision":0}), b"t");
    err(call(&mut h, current, b""), "stale-revision");
    assert_eq!(json(&mut h, json!({"op":"unknownConfigKeys","revision":1}), b""), findings);
    assert_eq!(json(&mut h, json!({"op":"preflight","includeContent":true}), b"")["content"], diagnostics);
}

#[test]
fn page_designs_are_opt_in_and_review_preserves_revision_guards() {
    let mut h = Host::default();
    let config = json!({"header":{"elements":[{"kind":"text","id":"label","content":"A lesson about rain",
        "placement":{"anchor":{"to":"page","edge":"top-left"}},"fontFamily":"EB Garamond"}]}});
    let review = json!({"op":"contentInConfig","config":config});
    let candidate = json(&mut h, review.clone(), &[]);
    assert_eq!(candidate[0]["elements"], json!(["header.elements[0]"]));
    let before = json!({"op":"contentInConfig","config":config,"metadata":{"author":["A lesson about rain"]}});
    assert_eq!(json(&mut h, before, &[]), json!([]));
    let current = json!({"op":"contentInConfig","revision":0});
    let design = json!({"op":"pageDesign","page":0,"revision":0});
    let caps = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert_eq!(caps["contentInConfig"], true);
    assert_eq!(caps["pageDesigns"], true);
    for invalid in [
        json!({"op":"contentInConfig","metadata":{}}),
        json!({"op":"contentInConfig","config":null}),
        json!({"op":"contentInConfig","config":{},"metadata":"invalid"}),
        json!({"op":"contentInConfig","config":{},"revision":1}),
    ] {
        err(call(&mut h, invalid, &[]), "configuration");
    }
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":config}), b"Test.");
    err(call(&mut h, current.clone(), &[]), "layout");
    err(call(&mut h, design.clone(), &[]), "layout");
    json(&mut h, json!({"op":"compose"}), &[]);
    let ordinary = json(&mut h, json!({"op":"page","page":0}), &[]);
    let mut enriched = json(&mut h, json!({"op":"page","page":0,"designs":true}), &[]);
    assert!(ordinary.get("design").is_none());
    let info = json(&mut h, design.clone(), &[]);
    assert_eq!(enriched.as_object_mut().unwrap().shift_remove("design"), Some(info.clone()));
    assert_eq!(ordinary, enriched);
    assert_eq!(info["role"], "body");
    assert_eq!(info["running"][0]["path"], "/header/elements/0");
    assert_eq!(info["running"][0]["content"], Value::Null);
    assert_eq!(json(&mut h, current.clone(), &[]), candidate);
    err(call(&mut h, json!({"op":"pageDesign","page":50}), &[]), "invalid-position");
    err(call(&mut h, json!({"op":"page","page":0,"designs":1}), &[]), "configuration");
    json(&mut h, json!({"op":"edit","chapter":0,"start":0,"end":1,"unit":"utf8","revision":0}), b"t");
    err(call(&mut h, current, &[]), "stale-revision");
    err(call(&mut h, design, &[]), "stale-revision");
    assert_eq!(json(&mut h, review, &[]), candidate);
    assert_eq!(json(&mut h, json!({"op":"pageDesign","page":0,"revision":1}), &[])["revision"], 1);
}

#[test]
fn reference_placement_is_an_optional_revision_scoped_address() {
    let mut h = Host::default();
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), b"")["referencePlacement"], true);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(
        &mut h,
        json!({"op":"open","config":{"layout":{"layoutType":"single"}}}),
        b"Before.\n\n:::pagebreak\n\nThe [dock]{#port}.",
    );
    json(&mut h, json!({"op":"compose"}), b"");
    let plain = json(&mut h, json!({"op":"target","key":"port"}), b"");
    assert_eq!(plain, json!({"block":[0,2],"number":"","label":"","title":"dock"}));
    let mut query = json!({"op":"target","key":"#sec:port","placement":true,"revision":0});
    let mut placed = json(&mut h, query.clone(), b"");
    assert_eq!(placed.as_object_mut().unwrap().remove("location"), Some(json!([1, 0])));
    assert_eq!(placed.as_object_mut().unwrap().remove("pageLabel"), Some(json!("2")));
    assert_eq!(plain, placed);
    query["key"] = "absent".into();
    assert!(json(&mut h, query.clone(), b"").is_null());
    query["placement"] = json!("yes");
    err(call(&mut h, query, b""), "configuration");
}

#[test]
fn the_plate_projection_is_small_and_matches_the_fragment_in_this_revision() {
    let mut h = Host::default();
    let resource = json!({"id":"lamp","kind":"bitmap","typeId":"figure","altText":"Lamp",
        "caption":"Dawn.","placement":{"plate":"bleed"},
        "bitmap":{"fileId":"lamp.png","width":200,"height":240,"format":"png"}});
    let preset = json!({"id":"book","version":2,"name":"Light","locale":"en","configVersion":postext_engine::CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Test"}],"resources":[resource],
        "config":{"header":{"elements":[]},"footer":{"elements":[]},"page":{"cutLines":{"enabled":true}}}});
    json(&mut h, json!({"op":"file","name":"preset.json"}), preset.to_string().as_bytes());
    json(&mut h, json!({"op":"file","name":"sample.md"}), b"Dawn.\n\n::resource{id=\"lamp\"}\n\nAt dusk.");
    json(
        &mut h,
        json!({"op":"file","name":"lamp.png"}),
        include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png"),
    );
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","kind":"project"}), &[]);
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 2);
    let design = json!({"op":"pageDesign","page":1,"revision":0});
    assert!(json(&mut h, json!({"op":"pageDesign","page":0}), &[]).get("plate").is_none());
    let info = json(&mut h, design.clone(), &[]);
    let page = json(&mut h, json!({"op":"page","page":1,"designs":true}), &[]);
    assert_eq!(info["role"], "plate");
    assert_eq!(info, page["design"]);
    let p = &info["plate"];
    let f = &page["fragments"][p["fragment"].as_u64().unwrap() as usize];
    assert_eq!(p["area"], "bleed");
    assert_eq!(p["frame"], f["bounds"]);
    assert_eq!(p["image"], f["object"]);
    assert_eq!(p["image"]["alt"], "Lamp");
    assert_eq!(p["image"]["bounds"], page["bleed"]);
    assert!(p["image"]["crop"].is_array() && p["scale"].as_f64().unwrap() > 1.);
    assert_eq!(p["band"]["color"], json!([255, 255, 255, 255]));
    json(&mut h, json!({"op":"edit","chapter":0,"start":0,"end":1,"unit":"utf8","revision":0}), b"d");
    err(call(&mut h, design, &[]), "stale-revision");
}

#[test]
fn title_and_tab_addresses_are_the_same_in_each_protocol_query() {
    let mut h = Host::default();
    let cases: Value = serde_json::from_str(include_str!("../../../migration/openers/word-tabs.json")).unwrap();
    let sample = &cases["both"];
    let source = sample["markdown"].as_str().unwrap();
    let at = source.find("Plan A").unwrap();
    let unit = source[..at].encode_utf16().count();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":sample["config"]}), source.as_bytes());
    assert_eq!(json(&mut h, json!({"op":"compose"}), &[])["pages"], 1);
    let frame = json(&mut h, json!({"op":"fragment","page":0,"fragment":1}), &[]);
    assert_eq!(frame["lines"], json!([]));
    assert_eq!(frame["callout"]["title"], "The coast");
    assert_eq!(frame["callout"]["header"][0]["role"], "generated");
    assert_eq!(frame["callout"]["label"]["placed"]["role"], "calloutLabel");
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["calloutFields"], true);
    assert_eq!(frame["callout"]["label"]["line"], 1);
    assert_eq!(frame["callout"]["label"]["source"]["start"]["utf8"], at);
    assert_eq!(frame["callout"]["label"]["placed"]["source"]["start"]["utf16"], unit);
    for line in 0..2 {
        let l = json(&mut h, json!({"op":"line","page":0,"fragment":1,"line":line}), &[]);
        if line == 0 {
            assert_eq!(l["role"], "calloutTitle");
            assert_eq!(l["source"], frame["callout"]["titleField"]["source"]);
        } else {
            assert_eq!(l, frame["callout"]["label"]["placed"]);
        }
        for op in ["tabs", "readings"] {
            assert_eq!(json(&mut h, json!({"op":op,"page":0,"fragment":1,"line":line}), &[]), json!([]));
        }
        let x = l["origin"][0].as_f64().unwrap() + l["advance"].as_f64().unwrap() / 2.;
        let y = l["baseline"].as_f64().unwrap() - 1.;
        let hit = json(&mut h, json!({"op":"hit","page":0,"x":x,"y":y}), &[]);
        assert_eq!(hit["target"]["caret"]["line"], line);
        assert_eq!(hit["source"], l["source"]);
    }
}

#[test]
fn a_statement_is_a_generated_paragraph_at_the_start_of_the_first_list_item() {
    let mut h = Host::default();
    let cases: Value = serde_json::from_str(include_str!("../../../migration/openers/word-tabs.json")).unwrap();
    let sample = &cases["runList"];
    let source = sample["markdown"].as_str().unwrap();
    let at = source.find("- Inside").unwrap();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","config":sample["config"]}), source.as_bytes());
    json(&mut h, json!({"op":"compose"}), &[]);
    let row = json(&mut h, json!({"op":"fragment","page":0,"fragment":2}), &[]);
    assert_eq!(row["generated"]["kind"], "statement");
    assert_eq!(row["generated"]["before"], true);
    assert_eq!(row["kind"], "paragraph");
    assert_eq!(row["source"]["start"]["utf8"], at);
    assert_eq!(row["source"]["start"], row["source"]["end"]);
    let line = json(&mut h, json!({"op":"line","page":0,"fragment":2,"line":0}), &[]);
    assert_eq!(line["role"], "generated");
    assert_eq!(line["source"], row["source"]);
    let body = json(&mut h, json!({"op":"fragment","page":0,"fragment":3}), &[]);
    assert_eq!(row["block"], body["block"]);
    assert!(body["generated"].is_null());
    assert_ne!(body["source"]["start"], body["source"]["end"]);
}

#[test]
fn overline_bounds_are_local_in_prediction_and_placed_on_the_page() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let cfg = json!({"bodyText":{"emphasis":"overline","italicColor":{"model":"hex","hex":"#385978"}}});
    json(&mut h, json!({"op":"open","config":cfg}), b"A *quiet coast*.");
    json(&mut h, json!({"op":"compose"}), &[]);
    let req = json!({"op":"line","page":0,"fragment":0,"line":0,"glyphs":true});
    let current = json(&mut h, req.clone(), &[]);
    assert_eq!(current["overlines"][0]["color"], json!([56, 89, 120, 255]));
    let mut change = json!({"op":"preview","chapter":0,"revision":0,"unit":"utf8",
        "start":3,"end":8,"glyphs":true});
    let predicted = json(&mut h, change.clone(), b"sunny");
    assert_eq!(json(&mut h, req.clone(), &[]), current);
    change["op"] = json!("edit");
    json(&mut h, change, b"sunny");
    let actual = json(&mut h, req, &[]);
    let a = &actual["overlines"][0]["bounds"];
    let b = &predicted["lines"][0]["overlines"][0]["bounds"];
    for i in 0..4 {
        let shift = if i < 2 { actual["origin"][i].as_f64().unwrap() } else { 0. };
        assert_eq!(a[i].as_f64().unwrap(), b[i].as_f64().unwrap() + shift);
    }
}

#[test]
fn the_document_tree_is_a_frame_of_the_pages_that_were_composed() {
    use postext_engine::vdt::compact::{Value as Wire, decode};
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let text = "One paragraph.\n\n:::pagebreak\n\nAnother one.";
    json(&mut h, json!({"op":"open","config":{"layout":{"layoutType":"single"}}}), text.as_bytes());
    err(call(&mut h, json!({"op":"documentTree"}), &[]), "layout");
    json(&mut h, json!({"op":"compose"}), &[]);
    let whole = call(&mut h, json!({"op":"documentTree","revision":0}), &[]);
    assert_eq!(whole.status, BINARY);
    let tree = decode(&whole.bytes).unwrap();
    let pages = tree.get("pages").unwrap().as_array().unwrap();
    assert_eq!(pages.len(), 2);
    assert!(matches!(pages[1].get("contentArea"), Some(Wire::Bounds(_))));
    let one = call(&mut h, json!({"op":"pageTree","page":1}), &[]);
    let one = decode(&one.bytes).unwrap();
    assert_eq!(one.get("contentArea"), pages[1].get("contentArea"));
    err(call(&mut h, json!({"op":"pageTree","page":2}), &[]), "invalid-position");
    err(call(&mut h, json!({"op":"documentTree","revision":3}), &[]), "stale-revision");
}

#[test]
fn paragraph_queries_refresh_registered_fonts_and_leave_the_open_book_intact() {
    const CELLS: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/fixtures/measurement/Unit500.ttf");
    let mut h = Host::default();
    let features = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert_eq!(features["measureParagraph"], true);
    assert_eq!(json(&mut h, json!({"op":"usesCjkCells"}), "日本語".as_bytes()), true);
    assert_eq!(json(&mut h, json!({"op":"usesCjkCells"}), b"Latin text"), false);
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let req = json!({"op":"measureParagraph","font":{"families":["Cells","EB Garamond"],"px":16},"text":"Text","widths":[100],"lineHeight":20});
    let before = json(&mut h, req.clone(), &[]);
    assert_ne!(before["lines"][0]["bbox"]["width"], 32);
    json(&mut h, json!({"op":"font","family":"Cells"}), CELLS);
    let exact = json(&mut h, req.clone(), &[]);
    assert_eq!(exact["lines"][0]["bbox"]["width"], 32);
    json(&mut h, json!({"op":"open"}), b"Chapter one.\n\nThis book must keep its own shape.");
    json(&mut h, json!({"op":"compose"}), &[]);
    let page = call(&mut h, json!({"op":"pageTree","page":0}), &[]);
    assert_eq!(page.status, BINARY);
    for (field, bad) in [("widths", json!([null])), ("font", json!({})), ("lineHeight", json!(0)), ("text", json!(12))]
    {
        let mut malformed = req.clone();
        malformed[field] = bad;
        err(call(&mut h, malformed, &[]), "configuration");
    }
    assert_eq!(json(&mut h, req, &[]), exact);
    assert_eq!(call(&mut h, json!({"op":"pageTree","page":0}), &[]).bytes, page.bytes);
}
