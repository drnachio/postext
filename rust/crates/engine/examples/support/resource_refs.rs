//! Resource styles and the same spellings applied to anchored text.
use postext_engine::{Snapshot, vdt::ReferenceKind};
use serde_json::{Value, json};

pub fn cases() -> Vec<Value> {
    let source: Value = serde_json::from_str(include_str!("../../../../migration/composed/reflow.json")).unwrap();
    let mut cases = Vec::new();
    for kind in ["after", "before", "prefix", "custom", "unnumbered", "implicit", "anchor", "section"] {
        for (style, attrs) in [
            ("default", ""),
            ("full", " style=full"),
            ("bare", " style=number"),
            ("title", " style=title"),
            ("page", " style=page"),
            ("folio", " style=pageNumber"),
            ("words", " style=page text=\"la costa\""),
            ("upper", " style=pageNumber case=upper"),
            ("lower", " style=full case=lower"),
            ("capital", " case=capitalize"),
            ("policy", ""),
            ("literal", " style=default"),
        ] {
            let resource = !matches!(kind, "anchor" | "section");
            let mut config = source["config"].clone();
            config["page"]["height"]["value"] = json!(304);
            config["page"]["width"]["value"] = json!(276);
            if matches!(style, "policy" | "literal") {
                config["crossRefs"] = json!({"defaultStyle":"page"});
            }
            if matches!(kind, "unnumbered" | "custom") {
                config["resourceTypes"] = json!([{"id":"ship-type","name":"lámina","shortLabel":"lám.",
                    "captionPrefix":"Lámina","resetOn":"never","counterFormat":"decimal",
                    "captionStyle":{"labelNumberGap":"\u{202f}"},
                    "numberingTemplate":if kind=="unnumbered"{""}else{"{n}"}}]);
            }
            let mut resources = Vec::new();
            if resource {
                let t = if matches!(kind, "unnumbered" | "custom") { "ship-type" } else { "figure" };
                resources.push(json!({"id":"ship","kind":"svg","typeId":t,
                    "svg":{"fileId":"ship.svg","width":100,"height":14},"placement":{"position":"top"}}));
            }
            let id = if kind == "prefix" { "fig:ship" } else { "ship" };
            let reference = format!("Véase :ref{{id=\"{id}\"{attrs}}}.");
            let target = match kind {
                "section" => "## Puerto {#ship}",
                "anchor" => "El [puerto]{#ship}.",
                _ => "::resource{id=\"ship\"}\n\nBarcos.",
            };
            let gap = "\n\n:::pagebreak\n\n:::numbering{format=decimal startAt=8}\n\n";
            let mut raw = match kind {
                "before" => format!("{reference}{gap}{target}"),
                "implicit" => reference,
                _ => format!("{target}{gap}{reference}"),
            };
            let from = source["text"]["old"].as_str().unwrap();
            let to = source["text"]["new"].as_str().unwrap();
            raw.push_str("\n\n");
            let start = raw.len();
            let changed = format!("{raw}{to}");
            raw.push_str(from);
            cases.push(json!({"key":format!("{kind}-{style}"),"refKey":id,"config":config,
                "resources":resources,"markdown":raw,"changed":changed,"from":from,"to":to,"start":start}));
        }
    }
    cases
}

pub fn target(v: &Snapshot, key: &str) -> Value {
    let target = v.reference_target(key).expect("known destination");
    let at = v.reference_location(key).expect("placed destination");
    let page = v.reference_page(key).unwrap();
    assert_eq!(page.index, at.page);
    let f = v.fragment(at).unwrap();
    json!({"block":target.block.index,"resource":matches!(target.kind,ReferenceKind::Resource(_)),
        "page":at.page,"folio":page.label.as_ref(),"fragment":at.fragment,
        "role":format!("{:?}",f.role),"anchor":f.anchor.as_deref()})
}
