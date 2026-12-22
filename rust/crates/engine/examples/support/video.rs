//! Same poster in normal flow, across the text and on its own sheet.
//! Compact specifications go through each builder's own media resolver.
use serde_json::{Value, json};

pub(super) fn cases() -> Vec<Value> {
    let mut cases: Vec<_> = super::review::cases()
        .into_iter()
        .filter(|case| {
            let key = case["key"].as_str().unwrap();
            key.starts_with("review-video-") || key.starts_with("review-source-")
        })
        .map(|mut case| {
            case["plates"] = true.into();
            case
        })
        .collect();
    let base = cases.iter().find(|r| r["key"] == "review-video-plain").unwrap().clone();
    for columns in [1, 2] {
        for mode in ["here", "top", "half", "fixed", "cw", "ccw", "upright", "content", "trim", "bleed"] {
            for kind in [
                "poster",
                "bitmap",
                "tiny",
                "wide",
                "tall",
                "dpi",
                "crop",
                "movie",
                "empty",
                "partial",
                "empty-crop",
                "zero",
                "compact",
                "implicit",
                "implicit-empty",
                "compact-crop",
            ] {
                let mut case = base.clone();
                case["key"] = format!("media-{columns}-{mode}-{kind}").into();
                let config = &mut case["config"];
                if columns == 2 {
                    config["page"]["width"]["value"] = 332.into();
                    config["layout"]["layoutType"] = "double".into();
                }
                if mode == "upright" {
                    config["layout"]["writingMode"] = "vertical-rl".into();
                }
                let resource = &mut case["resources"][0];
                resource["placement"] = match mode {
                    "top" | "upright" => json!({"position":"top"}),
                    "here" => json!({"position":"here"}),
                    "half" => json!({"position":"paragraph","width":0.5,"align":"right"}),
                    "fixed" => json!({"position":"here","width":{"value":68,"unit":"pt"},"align":"center"}),
                    "cw" | "ccw" => json!({"rotate":mode}),
                    _ => json!({"plate":mode}),
                };
                if matches!(kind, "crop" | "empty-crop" | "compact-crop") {
                    resource["crop"] = json!({"x":0.125,"y":0.25,"width":0.75,"height":0.5});
                }
                let movie = &mut resource["video"];
                let poster = &mut movie["poster"];
                match kind {
                    "poster" => {}
                    "bitmap" => {
                        let still = poster.take();
                        resource.as_object_mut().unwrap().shift_remove("video");
                        resource["kind"] = "bitmap".into();
                        resource["bitmap"] = still;
                    }
                    "tiny" | "wide" | "tall" | "zero" => {
                        let (w, h) = match kind {
                            "tiny" => (18, 12),
                            "wide" => (1920, 800),
                            "tall" => (200, 520),
                            _ => (0, 0),
                        };
                        poster["width"] = w.into();
                        poster["height"] = h.into();
                    }
                    "dpi" => poster["resolution"] = 600.into(),
                    "movie" | "empty" | "partial" | "empty-crop" => {
                        let fields = movie.as_object_mut().unwrap();
                        fields.shift_remove("poster");
                        if kind != "movie" {
                            fields.shift_remove("height");
                        }
                        if kind == "empty" || kind == "empty-crop" {
                            fields.shift_remove("width");
                        }
                    }
                    _ => {
                        let fields = movie.as_object_mut().unwrap();
                        fields.shift_remove("poster");
                        fields.shift_remove("fileId");
                        resource["file"] = "Reel.MP4".into();
                        if kind.starts_with("implicit") {
                            resource.as_object_mut().unwrap().shift_remove("kind");
                        }
                        if kind != "implicit-empty" {
                            resource["poster"] = "ship.png".into();
                            resource["width"] = 64.into();
                            resource["height"] = 84.into();
                        }
                        case["compact"] = true.into();
                    }
                }
                cases.push(case);
            }
        }
    }
    cases
}
