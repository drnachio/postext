//! Upright pictures in a vertical tier and either physical quarter turn.
use serde_json::{Value, json};

pub(super) fn cases() -> Vec<Value> {
    let source = super::plates::cases();
    let mut cases = Vec::new();
    for columns in [1, 2] {
        for mode in ["upright", "cw", "ccw"] {
            for kind in [
                "small",
                "wide",
                "tall",
                "large",
                "caption",
                "wrapped",
                "note",
                "bar",
                "above",
                "plain",
                "left",
                "center",
                "right",
                "inline",
                "cropped",
                "opening",
                "resolution",
                "svg",
                "narrow",
                "shallow",
                "ignored",
            ] {
                let fixture = match kind {
                    "wrapped" | "shallow" | "narrow" | "center" | "ignored" => "small",
                    "opening" => "start",
                    _ => kind,
                };
                let base = format!("{columns}-content-{fixture}");
                let mut case = source.iter().find(|row| row["key"] == base).unwrap().clone();
                case["key"] = format!("{columns}-{mode}-{kind}").into();
                let config = &mut case["config"];
                if mode == "upright" {
                    config["layout"]["writingMode"] = "vertical-rl".into();
                }
                if kind == "shallow" {
                    if mode == "upright" {
                        config["page"]["height"]["value"] = json!(if columns == 2 { 202 } else { 110 });
                    } else {
                        config["page"]["width"]["value"] = json!(if columns == 2 { 284 } else { 124 });
                    }
                }
                let resource = &mut case["resources"][0];
                let place = &mut resource["placement"];
                place.as_object_mut().unwrap().shift_remove("plate");
                if mode != "upright" || kind == "ignored" {
                    place["rotate"] = if mode == "upright" { "cw" } else { mode }.into();
                }
                if kind == "center" {
                    place["align"] = "center".into();
                }
                if kind == "narrow" {
                    place["width"] = json!({"unit":"pt","value":56});
                }
                if kind == "wrapped" {
                    resource["caption"] = "Costa. La luz del mar.".into();
                }
                if kind == "shallow" {
                    resource["caption"] = "Costa.".into();
                }
                cases.push(case);
            }
        }
    }
    cases
}
