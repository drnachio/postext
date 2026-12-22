//! Match source warnings separately from the visible text those lines produce.
use postext_engine::Snapshot;
use serde_json::{Value, json};

pub(super) fn cases() -> Vec<Value> {
    let source: Value = serde_json::from_str(include_str!("../../../../migration/composed/reflow.json")).unwrap();
    let mut config = source["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    config["codeStyle"] = json!({"fontFamily":"Lora","blocks":true});
    let resources = json!([{"id":"ship","kind":"svg","typeId":"figure","createdAt":0,"updatedAt":0,
        "caption":"Costa.","svg":{"fileId":"ship.svg","width":100,"height":14},"placement":{"position":"here"}}]);
    let mut cases = Vec::new();
    let mut sample = |key: String, text: String, from: &str, to: &str| {
        let start = text.find(from).unwrap();
        let changed = text.replacen(from, to, 1);
        cases.push(json!({"key":key,"config":config,"resources":resources,"plates":false,"literal":true,
            "markdown":text,"changed":changed,"start":start,"from":from,"to":to}));
    };
    for (name, row) in [
        ("open", ":::banana\nLuz"),
        ("words", "  :::sidebar with words  "),
        ("several", ":::area-2{x=1}\n:::sin-cierre\n:::"),
        ("unknown-after", "Azul\n :::zona {x=1}   "),
        ("upper", ":::Banana {style=x}"),
        ("underscore", ":::bad_name"),
        ("capital-end", ":::badName"),
        ("leading-number", ":::1bad"),
        ("dash", ":::zona-"),
        ("dash-capital", ":::zona-A"),
        ("digits", ":::zone12-name3"),
        ("fence-space", ":::  island {x=2}"),
        ("accent", ":::élève\n:::año"),
        ("extra", "::::panel"),
        ("punctuation", ":::leaf~more"),
        ("tabs", "\t:::zone\t{a=1}  \t"),
        ("unclosed", "::resource{id=ship}"),
        ("glued", "Texto\n::resource{id=\"ship\"}"),
        ("valid", "::resource{id=\"ship\"}"),
        ("spaced", ":: resource {id=\"ship\"}"),
        ("no-attributes", "::resource"),
        ("followed", "::resource names something"),
        ("standalone", "::figure"),
        ("pseudo", "::before and ::after are pseudo-elements."),
        ("pseudo-braces", "::before { width: 30px }"),
        ("prose", "Texto ::resource{id=ship} y :::foo."),
        ("resource-space", " ::resource   "),
        ("unknown", "::picture-2{id=\"a\"}"),
        ("misspelling", "::resourse{"),
        ("double-space", "::  figure { x=y }"),
        ("embedded-close", "::figure}"),
        ("wrong-case", "::Resource{id=ship}"),
        ("punctuation-embed", "::resource_id"),
        ("empty", "::\n:::\n::::"),
        ("end-dash", "::figure-"),
        ("escaped", "\\::resource{id=ship}\n\\:::zone"),
        ("code", "~~~text\n::resource{id=ship}\n:::zone\n~~~"),
        ("quote", "> ::resource{id=ship}\n> :::zone"),
        ("list", "- ::resource{id=ship}\n- :::zone"),
        ("heading", "## ::resource{id=ship}"),
        ("math", "$$\n:::inside\n$$"),
        ("nonbreaking", "\u{00a0}:::zona\u{00a0}"),
        ("ideographic", "\u{3000}::figure{x=3}\u{3000}"),
        ("bom", "\u{feff}:::zona\u{feff}"),
        ("next-line", "\u{85}:::zona\u{85}"),
        ("unicode", "Mar 🌅. Ría.\n :::beta \n::figura{a=🌅}"),
        ("after-break", ":::pagebreak\n\n::figure{id=\"ship\"}\n\n:::salto"),
        ("embed-indent", "  ::resource{id=ship}  \n::figure{costa}"),
        ("footnote", "Sea[^a].\n\n[^a]: :::note\n  ::picture{x}"),
        ("code-span", "*Río*.\n::resource{id=ship}\nMar."),
        ("nested", ":::callout\n\n:::island\n\n::resource{id=ship}\n\n:::"),
    ] {
        sample(format!("literal-{name}"), format!("Alba.\n\n{row}\n\nSur."), "Alba", "Bahía 🌅");
    }
    for name in [
        "pagebreak",
        "numbering",
        "columnbreak",
        "space",
        "toc",
        "index",
        "bibliography",
        "references",
        "verse",
        "page",
        "strip",
        "figure",
        "solutions",
        "terms",
        "glossary",
        "callout",
        "paragraphs",
        "part",
        "columns",
        "paper",
        "diecut",
        "frame",
        "module",
        "exercise",
        "solution",
        "hint",
        "abstract",
        "acknowledgments",
        "acknowledgements",
        "data-availability",
        "conflict",
        "supplementary",
    ] {
        sample(format!("name-{name}"), format!("Alba.\n\n:::{name} con texto\n\nSur."), name, "unknown-2");
    }
    for (name, before, after) in [
        ("repair", "::resource{id=ship}", "::resource{id=\"ship\"}"),
        ("break-embed", "::resource{id=\"ship\"}", "::resource{id=ship}"),
        ("replace", ":::zona", "::blank{}"),
        ("escape", "::resource", "\\::resource"),
        ("code-on", "::figure{id=x}", "~~~\n::figure{id=x}\n~~~"),
        ("join", "Mar.\n\n::resource{id=\"ship\"}", "Mar.\n::resource{id=\"ship\"}"),
        ("separate", "Mar.\n::resource{id=\"ship\"}", "Mar.\n\n::resource{id=\"ship\"}"),
        ("page-on", ":::zona", ":::pagebreak\n\n:::zona"),
    ] {
        sample(format!("edit-{name}"), format!("Alba.\n\n{before}\n\nSur."), before, after);
    }
    sample("front".into(), "---\ntitle: Cádiz\n---\n\nAlba 🌅.\n\n  :::isla  \n\n::figure{x}".into(), "Alba", "Mañana");
    sample("crlf".into(), "Alba.\r\n\r\n  :::zona  \r\n::figure{x}\r\n\r\nFin.".into(), "Alba", "Mañana");
    for n in [4, 8, 11, 15, 27] {
        sample(
            format!("split-{n}"),
            format!("Alba.\n\n{}:::isla\n::figure{{x}}\n\nSur.", "Ría de Vigo y luz del mar. ".repeat(n) + "\n"),
            "Alba",
            "Mar en calma al amanecer junto al río",
        );
    }
    cases
}

pub(super) fn project(view: &Snapshot) -> Value {
    view.markup_notices()
        .into_iter()
        .map(|n| {
            let mut value = json!({"kind":n.kind.code(),"name":n.name.as_ref(),
            "sourceStart":n.source.start.utf16,"sourceEnd":n.source.end.utf16,
            "startByte":n.source.start.utf8,"endByte":n.source.end.utf8});
            if let Some(page) = n.page {
                value["pageIndex"] = page.into();
            }
            value
        })
        .collect::<Vec<_>>()
        .into()
}
