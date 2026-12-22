//! A heading before an atomic item and a float next to an explicit break.
//! Keep the four failures from the separate review intact.
use postext_engine::{Snapshot, vdt::Role};
use serde_json::{Value, json};

fn source(v: &mut Value, raw: String) {
    let before = v["from"].as_str().unwrap();
    let start = raw.find(before).unwrap();
    let changed = raw.replacen(before, v["to"].as_str().unwrap(), 1);
    v["start"] = start.into();
    v["markdown"] = raw.into();
    v["changed"] = changed.into();
}

pub(super) fn cases() -> Vec<Value> {
    let controls = super::review::cases();
    let base = |key: &str| {
        let mut v = controls.iter().find(|c| c["key"] == key).unwrap().clone();
        v["plates"] = true.into();
        v["transitions"] = true.into();
        v
    };
    let mut out = vec![];
    let art = "::resource{id=\"ship\"}";
    for columns in [1, 2] {
        let initial = base(&format!("review-{columns}-heading"));
        out.push(initial.clone());
        for form in ["here", "paragraph", "free", "rules", "fill", "run", "tiny", "text", "page", "column"] {
            for n in 0..=9 {
                let mut v = initial.clone();
                v["key"] = format!("keep-{columns}-{form}-{n}").into();
                let mut title = "## El puerto".to_string();
                let mut next = art;
                match form {
                    "paragraph" => v["resources"][0]["placement"]["position"] = "paragraph".into(),
                    "free" => v["config"]["headings"]["keepWithNext"] = false.into(),
                    "rules" | "fill" => v["config"]["headings"]["keepWithNextSplit"] = form.into(),
                    "run" => title.push_str("\n\n### La mar"),
                    "tiny" => v["resources"][0]["bitmap"]["height"] = 8.into(),
                    "text" => next = "Olas en la boca del puerto y velas en el mar. Regresa el barco a la costa.",
                    "page" => title.push_str("\n\n:::pagebreak"),
                    "column" => title.push_str("\n\n:::columnbreak"),
                    _ => (),
                }
                source(&mut v, format!("{}Alba.\n\n{title}\n\n{next}\n\nSur.", "Ría.\n\n".repeat(n)));
                out.push(v);
            }
        }
    }
    out.push(base("review-vertical-embed"));
    out.push(base("review-vertical-both"));
    for columns in [1, 2] {
        for flow in ["flat", "upright"] {
            for place in ["auto", "top", "bottom", "here"] {
                for cite in ["alone", "cited"] {
                    for split in ["page", "twice", "column", "none"] {
                        for end in ["end", "body"] {
                            let mut v = base(&format!("review-{columns}-heading"));
                            v["key"] = format!("break-{columns}-{flow}-{place}-{cite}-{split}-{end}").into();
                            if flow == "upright" {
                                v["config"]["layout"]["writingMode"] = "vertical-rl".into();
                            }
                            v["resources"][0]["placement"] =
                                if place == "auto" { json!({}) } else { json!({"position":place}) };
                            let lead = if cite == "alone" { "Alba." } else { "Alba. Véase :ref{id=ship}." };
                            let br = match split {
                                "page" => ":::pagebreak\n\n",
                                "twice" => ":::pagebreak\n\n:::pagebreak\n\n",
                                "column" => ":::columnbreak\n\n",
                                _ => "",
                            };
                            let tail = if end == "end" { "" } else { "\n\nSur." };
                            source(&mut v, format!("{lead}\n\n{br}{art}{tail}"));
                            out.push(v);
                        }
                    }
                }
            }
        }
    }
    out
}

pub(super) fn headings(v: &Snapshot) -> Value {
    let units = |n: f64| (n * 1e5).round() as i64;
    let mut headings = Vec::new();
    for p in v.pages() {
        for f in p.fragments.iter().filter(|f| matches!(f.role, Role::Heading(_))) {
            for l in f.lines.iter() {
                let r = l.exchange_bounds(v.styles().page.page_to_flow(p.trim));
                let source = v.exchange_line_source(f, l).unwrap().utf16();
                headings.push(json!([
                    p.index,
                    f.column,
                    v.exchange_line_text(f, l),
                    source.start,
                    source.end,
                    units(r.x),
                    units(r.y),
                    units(r.width),
                    units(r.height),
                    units(r.y + l.exchange_baseline(v.fonts()))
                ]));
            }
        }
    }
    headings.into()
}
