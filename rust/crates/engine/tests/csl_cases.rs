//! Works and citations in every bundled style and locale, with the values of
//! 1.x. `rust/migration/csl-cases.mjs --from` writes them again. Each case
//! covers causes that made the native processor write something else.
#![cfg(feature = "csl")]
use postext_engine::citations::csl::{Cite, Cluster, Options, Processor, locales, styles};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CASES: &str = include_str!("../../../migration/csl-cases.json");

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn cluster(c: &Value) -> Cluster {
    let cite = |v: &Value| Cite {
        id: text(&v["id"]),
        locator: text(&v["locator"]),
        label: text(&v["label"]),
        prefix: text(&v["prefix"]),
        suffix: text(&v["suffix"]),
        suppress_author: v["suppressAuthor"] == true,
    };
    Cluster {
        items: list(&c["items"]).iter().map(cite).collect(),
        narrative: c["mode"] == "narrative",
        note_index: c["noteIndex"].as_u64().unwrap() as usize,
    }
}

#[test]
fn citations_and_works_are_those_of_1x() {
    let data: Value = serde_json::from_str(CASES).unwrap();
    let mut seen = [BTreeSet::new(), BTreeSet::new()];
    let mut wrong = Vec::new();
    for case in list(&data["cases"]) {
        let (options, expected, name) = (&case["options"], &case["result"], text(&case["name"]));
        let (style, tag) = (text(&options["style"]), text(&options["locale"]));
        let given = Options {
            collapse_ranges: options["collapseRanges"].as_bool(),
            unnumbered_notes: options["unnumberedNotes"] == true,
        };
        let processor = Processor::new(&style, &tag).unwrap().with_options(given);
        let clusters: Vec<_> = list(&case["clusters"]).iter().map(cluster).collect();
        let ids: Option<Vec<_>> = case["ids"].as_array().map(|ids| ids.iter().map(text).collect());
        let out = processor.process(list(&options["items"]), &clusters, ids.as_deref()).unwrap();
        assert_eq!(expected["kind"] == "note", processor.is_note(), "{name}");
        assert_eq!(expected["numeric"], processor.is_numeric(), "{name}");
        let theirs = list(&expected["citations"]);
        assert_eq!(out.citations.len(), theirs.len(), "{name}");
        for (i, (ours, theirs)) in out.citations.iter().zip(theirs).enumerate() {
            if ours.html() != text(theirs) {
                wrong.push(format!("{name}, citation {i}\n  1.x    {}\n  native {}", text(theirs), ours.html()));
            }
        }
        let list_of = &expected["bibliography"];
        let theirs: Vec<_> = list(&list_of["entries"]).iter().map(|e| text(&e["id"])).collect();
        let order: Vec<_> = out.bibliography.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(order, theirs, "{name}");
        assert_eq!(list_of["hangingIndent"], out.bibliography.hanging_indent, "{name}");
        assert_eq!(list_of["labelColumn"], json!(out.bibliography.label_column), "{name}");
        assert_eq!(list_of["entrySpacing"], json!(out.bibliography.entry_spacing), "{name}");
        for (ours, theirs) in out.bibliography.entries.iter().zip(list(&list_of["entries"])) {
            for (what, ours, theirs) in
                [("work", ours.html(), &theirs["html"]), ("label", ours.label.html(), &theirs["label"])]
            {
                if ours != text(theirs) {
                    wrong.push(format!("{name}, {what}\n  1.x    {}\n  native {ours}", text(theirs)));
                }
            }
        }
        seen[0].insert(style);
        seen[1].insert(tag);
    }
    assert!(wrong.is_empty(), "{} differences\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(seen.map(|names| names.len()), [styles().len(), locales().len()]);
}
