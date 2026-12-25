//! What a book reports about its comics. The expected values are those of
//! the engine of 1.x for the same text.
use postext_engine::{Engine, OpenOptions};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

/// The kind, the offsets, the page and the other fields of each finding.
fn told(text: &str) -> Vec<Value> {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let spec = json!({"name": "Test", "version": 1, "id": "test", "configVersion": postext_engine::CONFIG_VERSION,
        "locale": "en", "markdown": "0.md", "config": {},
        "resources": [{"id": "wide", "typeId": "figure", "kind": "bitmap",
            "bitmap": {"fileId": "wide.png", "width": 400, "height": 100, "format": "png"},
            "safeArea": {"x": 0.1, "y": 0.1, "width": 0.8, "height": 0.8},
            "anchors": [{"id": "ana", "x": 0.05, "y": 0.5}, {"id": "bea", "x": 0.5, "y": 0.5}]}]});
    let files = BTreeMap::<String, Arc<[u8]>>::from([
        ("preset.json".into(), Arc::from(spec.to_string().as_bytes())),
        ("0.md".into(), Arc::from(text.as_bytes())),
    ]);
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let book = engine.compose(&doc).unwrap();
    let list = book.findings().into_iter().filter(|f| f.kind().starts_with("comic"));
    list.map(|f| {
        assert!(!f.message().is_empty());
        let d = f.details.as_object().unwrap();
        let rest: Vec<_> = d
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "kind" | "sourceStart" | "sourceEnd" | "pageIndex"))
            .map(|(_, v)| v.clone())
            .collect();
        json!([
            d["kind"].as_str().unwrap().trim_start_matches("comic"),
            d["sourceStart"],
            d["sourceEnd"],
            d["pageIndex"],
            rest
        ])
    })
    .collect()
}
fn same(text: &str, expected: Value) {
    assert_eq!(Value::from(told(text)), expected, "{text}");
}

#[test]
fn a_grid_that_cannot_be_read_is_reported() {
    same(
        ":::page{split=\"30 / x | *\"}\n::panel\n::panel\n::panel\n:::\n",
        json!([
            ["SplitSyntax", 20, 22, 0, ["\"x\" is not a size"]],
            ["SplitSyntax", 22, 23, 0, ["a list mixes \"/\" and \"|\": put one of them inside brackets"]]
        ]),
    );
    same(
        "Text.\n\n:::page{split=\"70 / 50\"}\n::panel\n::panel\n:::\n",
        json!([["SplitOverflow", 22, 29, 1, [120.0]]]),
    );
    same(":::page{split=\"* / *\"}\n::panel\n:::\n", json!([["PanelCount", 0, 22, 0, [1, 2]]]));
    same("😀 a\n\n:::strip{split=\"*\"}\n::panel\n::panel\n:::\n", json!([["PanelCount", 6, 25, 0, [2, 1]]]));
    same(":::page{split=\"*\"}\n::panel{inset=}\n::panel{inset=\"10 10 10 10\"}\n:::\n", json!([]));
}

#[test]
fn lines_and_names_that_lead_nowhere_are_reported() {
    same(
        ":::page\nStray *one*\n  more\n::panel\nNo key\n:::\n",
        json!([["StrayText", 8, 26, 0, ["Stray one more"]], ["StrayText", 35, 41, 0, ["No key"]]]),
    );
    same(
        ":::page\n::panel\nana{wisper loud style=loud}: Hi\nana{style=zz wisper}: Hi\nana{loud}: Hi\n:::\n",
        json!([
            ["UnknownBalloonStyle", 16, 42, 0, ["loud"]],
            ["UnknownBalloonStyle", 16, 42, 0, ["wisper"]],
            ["UnknownBalloonStyle", 48, 67, 0, ["zz"]],
            ["UnknownBalloonStyle", 48, 67, 0, ["wisper"]],
            ["UnknownBalloonStyle", 73, 81, 0, ["loud"]]
        ]),
    );
    same(
        ":::page\n::panel{art=nope pop=nope2}\n::panel{art=nope}\n:::\n",
        json!([
            ["UnknownArt", 20, 24, 0, ["nope"]],
            ["UnknownArt", 29, 34, 0, ["nope2"]],
            ["UnknownArt", 48, 52, 0, ["nope"]]
        ]),
    );
    same(
        ":::page\n::panel{box=nobox}\n::panel{text box=\"zz\"}\nHello\n::panel{box=}\n:::\n",
        json!([
            ["PanelFrame", 20, 25, 0, ["unknownBox", 0, "nobox"]],
            ["PanelFrame", 45, 47, 0, ["unknownBox", 1, "zz"]]
        ]),
    );
}

#[test]
fn pictures_and_their_speakers_are_compared_with_the_panels() {
    let text = ":::page\n::panel{art=wide}\nzoe: hi\nzoe: hi\nana: hi\n::panel\nmax:\n:::\n\n:::page\n::panel{art=wide}\nzoe: hi\n:::\n";
    let found = told(text);
    let speakers: Vec<_> = found.iter().filter(|f| f[0] == "UnknownSpeaker").collect();
    assert_eq!(
        json!(speakers),
        json!([
            ["UnknownSpeaker", 26, 29, 0, ["zoe"]],
            ["UnknownSpeaker", 58, 61, 0, ["max"]],
            ["UnknownSpeaker", 94, 97, 1, ["zoe"]]
        ])
    );
    same(
        "A\n\n:::page{split=\"* [10 | *]\"}\n::panel{art=wide}\nana: hi\n::panel\n:::\n",
        json!([["AnchorOutsideSafeArea", 43, 47, 1, ["wide", "ana"]], ["PanelLetterbox", 31, 48, 1, ["wide", 0]]]),
    );
}

#[test]
fn a_balloon_without_room_is_reported() {
    let long = "This is a very long sentence that cannot possibly fit within a tiny panel, \
        extraordinarily incomprehensible.";
    let found = told(&format!(":::page{{split=\"* [5 | *] / 80\"}}\n::panel\nana: {long}\n::panel\n::panel\n:::\n"));
    assert_eq!(found.len(), 1, "{found:?}");
    let f = &found[0];
    assert_eq!(
        json!([f[0], f[1], f[2], f[3], f[4][0], f[4][1]]),
        json!(["BalloonOverflow", 40, 153, 0, 0, ["outside"]])
    );
}

#[test]
fn text_that_does_not_fit_its_panel_is_reported() {
    let line = "The storm came in from the west before noon and nobody on the quay had seen the glass fall so far. ";
    let text = format!(
        "# One\n\n:::page{{split=\"5 / *\"}}\n::panel{{text}}\n{}\n\nAnd then a second paragraph of the same length, to \
         be sure that the text does not fit in its panel at all, whatever the scale.\n\nAnd then a third.\n\nAnd a \
         fourth.\n::panel\nAna: Hi.\n:::\n",
        line.repeat(3)
    );
    let end = text.find("\n::panel\nAna").unwrap();
    same(&text, json!([["PanelFrame", 44, end, 1, ["textOverflow", 0, 18.6]]]));
}
