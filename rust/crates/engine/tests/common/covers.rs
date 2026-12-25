//! A cover in the fields that 1.x gives it.
use postext_engine::Rect;
use postext_engine::cover::{Cover, Notice, Panel, Sheet, Zone};
use serde_json::{Map, Value, json};

fn rect(r: Rect) -> Value {
    json!({"x": r.x, "y": r.y, "width": r.width, "height": r.height})
}

fn sheet(sheet: &Sheet) -> Value {
    let zone = |zone: &Zone| json!({"name": Panel::name(zone.panel), "rect": rect(zone.rect), "safe": rect(zone.safe)});
    let lines: Vec<_> =
        sheet.lines.iter().map(|(x, kind)| json!({"x": x, "kind": format!("{kind:?}").to_lowercase()})).collect();
    json!({"kind": format!("{:?}", sheet.form).to_lowercase(), "width": sheet.width, "height": sheet.height,
        "trim": rect(sheet.trim), "bleed": sheet.bleed, "spine": sheet.spine, "lines": lines,
        "zones": sheet.zones.iter().map(zone).collect::<Vec<_>>()})
}

fn issue(notice: &Notice) -> Value {
    let mut out = json!({"kind": notice.kind});
    for (key, value) in notice.data.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out
}

/// A picture of the book is the same in both, so its length is enough.
fn short(svg: &str) -> String {
    let mut out = String::new();
    for (i, part) in svg.split("base64,").enumerate() {
        if i == 0 {
            out.push_str(part);
            continue;
        }
        let end = part.find('"').unwrap_or(part.len());
        let data = if end < 200_000 { part[..end].to_owned() } else { format!("#{end}") };
        out += &format!("base64,{data}{}", &part[end..]);
    }
    out
}

pub fn write(key: &Value, cover: &Cover) -> Value {
    let config = cover.document.config();
    let mut files = Map::new();
    let mut resources = Vec::new();
    for resource in cover.document.resources().iter().filter(|r| r.id().starts_with("postext-cover")) {
        let name = resource.file().unwrap();
        let svg = String::from_utf8(cover.document.file(name).unwrap().to_vec()).unwrap();
        files.insert(name.to_owned(), short(&svg).into());
        resources.push(resource.metadata().clone());
    }
    json!({"key": key, "sheet": sheet(&cover.sheet), "barcodeBox": cover.barcode_box.map(rect),
        "issues": cover.notices.iter().map(issue).collect::<Vec<_>>(), "page": config["page"],
        "template": config["pageTemplates"].as_array().unwrap().last(), "styles": config["paragraphStyles"],
        "writing": config["layout"]["writingMode"], "markdown": cover.document.chapter(0).unwrap().source.text(),
        "resources": resources, "files": files})
}
