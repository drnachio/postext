//! Ordinary resource bodies. Keep the two fit modes and resolution
//! sources in the same grid so a changed default cannot mask a drift.
use serde_json::{Value, json};

pub(super) fn cases() -> Vec<Value> {
    let source = super::review::cases().into_iter().find(|r| r["key"] == "review-video-plain").unwrap();
    let mut cases = vec![];
    for fit in [false, true] {
        for slot in ["first", "here", "break", "half", "fixed", "column", "top", "bottom", "span"] {
            for kind in [
                "lamp",
                "svg",
                "small",
                "wide",
                "tall",
                "oversize",
                "near",
                "crop",
                "svgcrop",
                "ppi",
                "low",
                "policy",
                "file",
                "conflict",
                "header",
                "uncertain",
                "unknown",
                "caption",
                "note",
                "band",
                "above",
                "body",
                "safe",
                "inside",
                "safezoom",
            ] {
                let mut case = source.clone();
                let mode = if fit { "fit" } else { "natural" };
                case["key"] = format!("still-{mode}-{slot}-{kind}").into();
                case["plates"] = true.into();
                let config = &mut case["config"];
                config["layout"]["fitFiguresToPage"] = fit.into();
                if matches!(slot, "column" | "span") {
                    config["page"]["width"]["value"] = json!(332);
                    config["layout"]["layoutType"] = "double".into();
                }
                let place = match slot {
                    "top" | "bottom" => json!({"position":slot}),
                    "span" => json!({"position":"top", "span":"page"}),
                    "half" => json!({"position":"here","width":0.5,"align":"right"}),
                    "fixed" => json!({"position":"paragraph","width":{"value":68,"unit":"pt"},"align":"center"}),
                    _ => json!({"position":"here"}),
                };
                let (w, h) = match kind {
                    "small" => (42, 31),
                    "wide" => (400, 88),
                    "tall" | "safe" | "safezoom" => (200, 260),
                    "oversize" => (180, 360),
                    "near" => (144, 176),
                    "unknown" => (0, 0),
                    _ => (200, 240),
                };
                let svg = kind.starts_with("svg");
                let ty = if svg { "svg" } else { "bitmap" };
                let mut pic = json!({"id":"ship","typeId":"figure","kind":ty,"createdAt":0,"updatedAt":0,
                    "altText":"Velero","placement":place});
                pic[ty] = json!({"width":w,"height":h});
                if svg {
                    pic[ty]["fileId"] = "ship.svg".into();
                } else {
                    pic[ty]["fileId"] = "ship.png".into();
                    pic[ty]["format"] = "png".into();
                }
                if matches!(kind, "file" | "conflict" | "header" | "uncertain") {
                    config["layout"]["bitmapResolution"] = "file".into();
                    pic[ty]["fileResolution"] = match kind {
                        "uncertain" => json!(72.45),
                        "header" => json!(96),
                        _ => json!(180),
                    };
                }
                match kind {
                    "ppi" | "conflict" => pic[ty]["resolution"] = 144.into(),
                    "low" => pic[ty]["resolution"] = 36.into(),
                    "policy" => config["layout"]["bitmapResolution"] = 180.into(),
                    "crop" | "svgcrop" => pic["crop"] = json!({"x":0.125,"y":0.25,"width":0.75,"height":0.5}),
                    "safe" | "safezoom" => {
                        pic["safeArea"] = json!({"x":0.25,"y":0.125,"width":0.5,"height":0.5});
                        if kind == "safezoom" {
                            pic["crop"] = json!({"x":0.125,"y":0.0625,"width":0.75,"height":0.875});
                        }
                    }
                    "caption" | "note" | "band" | "above" | "body" | "inside" => {
                        pic["caption"] = "Costa.".into();
                        if kind != "caption" {
                            pic["note"] = "Archivo.".into();
                        }
                        if kind == "band" {
                            config["captionStyle"]["backgroundEnabled"] = true.into();
                            config["captionStyle"]["padding"] = json!({"value":3,"unit":"pt"});
                            config["captionStyle"]["background"] = json!({"model":"hex","hex":"#eeddcc"});
                        }
                        if kind == "above" {
                            config["captionStyle"]["position"] = "above".into();
                        }
                        if kind == "body" {
                            pic["placement"]["captionMeasure"] = "body".into();
                            pic["caption"] = "La costa del norte.".into();
                        }
                        if kind == "inside" {
                            pic["placement"]["captionSide"] = "inside".into();
                        }
                    }
                    _ => (),
                }
                case["resources"] = json!([pic]);
                let embed = "::resource{id=\"ship\"}";
                let markdown = match slot {
                    "first" => format!("{embed}\n\nAlba.\n\nSur."),
                    "break" => format!("Alba.\n\n:::pagebreak\n\n{embed}\n\nSur."),
                    _ => format!("Alba.\n\n{embed}\n\nSur."),
                };
                case["start"] = markdown.find("Alba").unwrap().into();
                case["changed"] = markdown.replacen("Alba", case["to"].as_str().unwrap(), 1).into();
                case["markdown"] = markdown.into();
                cases.push(case);
            }
        }
    }
    cases
}
