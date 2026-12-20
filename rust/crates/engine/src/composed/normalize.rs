//! Resolve design defaults without using layout or font services.
use super::{array, choose, merge::Named, nonempty, take};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn length(v: &Value) -> bool {
    v["value"].is_number() && choose(&v["unit"], &["cm", "mm", "in", "pt", "px", "em", "rem"]).is_some()
}
pub(super) fn dim(v: &Value) -> bool {
    length(v) && v["value"].as_f64().is_some_and(|n| n >= 0.)
}
fn zero(v: &Value) -> Value {
    if dim(v) { v.clone() } else { json!({"unit":"mm","value":0}) }
}
fn size(v: &Value) -> Option<Value> {
    if matches!(v.as_str(), Some("auto" | "fill")) {
        Some(v.clone())
    } else if let Some(percent) = v.get("percent") {
        Some(json!({"percent":percent.as_f64()?.clamp(0.,100.)}))
    } else {
        dim(v).then(|| json!({"value":v["value"],"unit":v["unit"]}))
    }
}
fn sides(v: &Value, mirror: bool) -> Value {
    let mut pad = json!({});
    for side in ["top", "right", "bottom", "left"] {
        if dim(&v[side]) {
            pad[side] = v[side].clone();
        }
    }
    if mirror && v["mirror"].is_boolean() {
        pad["mirror"] = v["mirror"].clone();
    }
    pad
}
fn has_fields(v: &Value) -> bool {
    v.as_object().is_some_and(|m| !m.is_empty())
}
fn scale(v: &Value, fallback: f64) -> f64 {
    v.as_f64().filter(|n| *n > 0.).map_or(fallback, |n| n.min(1.))
}
fn retain(v: &mut Value, key: &str, words: &[&str]) {
    if choose(&v[key], words).is_none() {
        take(v, key);
    }
}
pub(super) fn labels(v: &Value) -> Vec<Value> {
    array(v)
        .iter()
        .filter(|s| s["id"].is_string())
        .map(|s| {
            let mut label = s.clone();
            retain(&mut label, "fontStyle", &["normal", "italic"]);
            retain(&mut label, "textTransform", &["none", "uppercase"]);
            label["minScale"] = scale(&s["minScale"], 0.85).into();
            label
        })
        .collect()
}

fn grid(v: &Value) -> Option<Value> {
    let columns = v["columns"].as_f64().filter(|n| *n >= 1.)?.round();
    let rows = v["rows"].as_f64().filter(|n| *n >= 1.)?.round();
    Some(json!({"columns":columns,"rows":rows,"columnGap":zero(&v["columnGap"]),"rowGap":zero(&v["rowGap"])}))
}
fn cell(v: &Value, grid: &Value) -> Option<Value> {
    let columns = grid["columns"].as_f64()?;
    let rows = grid["rows"].as_f64()?;
    let x = v["col"].as_f64()?.round().clamp(1., columns);
    let y = v["row"].as_f64()?.round().clamp(1., rows);
    Some(json!({"col":x,"row":y,
        "cols":v["cols"].as_f64().unwrap_or(1.).round().clamp(1.,columns-x+1.),
        "rows":v["rows"].as_f64().unwrap_or(1.).round().clamp(1.,rows-y+1.)}))
}

// Names of supported trims. Explicit positive lengths override preset dimensions.
pub(super) fn preset(name: &str) -> Option<(f64, f64)> {
    Some(match name {
        "11x17" => (110., 170.),
        "12x19" => (120., 190.),
        "17x24" => (170., 240.),
        "21x28" => (210., 280.),
        "broadsheet" => (375., 597.),
        "berliner" => (315., 470.),
        "tabloid" => (280., 430.),
        "compact" => (297., 420.),
        "70x90/32" => (107., 165.),
        "84x108/32" => (130., 200.),
        "60x90/16" => (145., 215.),
        "70x108/16" => (170., 260.),
        "84x108/16" => (205., 260.),
        "60x84/8" => (205., 290.),
        _ => return None,
    })
}

pub(super) fn template(raw: &Value, mut fields: Value, paths: &Value) -> Value {
    let role = nonempty(&fields["role"]).unwrap_or("composed");
    let module = role == "module";
    let mut t = json!({"id":raw["id"],"role":role,"gutter":zero(&fields["gutter"]),
         "spread":fields["spread"]==true,"area":choose(&fields["area"],&["content","trim","bleed"]).unwrap_or("content")});
    if raw["name"].is_string() {
        t["name"] = raw["name"].clone();
    }
    if let Some(g) = grid(&fields["grid"]) {
        t["grid"] = g;
    }
    if module {
        let width = &fields["width"];
        if width == "fill" || dim(width) {
            t["width"] = width.clone();
        } else if let Some(p) = width["percent"].as_f64().filter(|p| *p > 0.) {
            t["width"] = json!({"percent":p});
        }
        for key in ["grow", "shrink"] {
            if fields[key].as_f64().is_some_and(|v| v >= 0.) {
                t[key] = fields[key].clone();
            }
        }
    } else if fields["page"].is_object() {
        let page = &fields["page"];
        let mut normalized = json!({});
        if let Some(id) = page["sizePreset"].as_str().filter(|id| *id == "custom" || preset(id).is_some()) {
            normalized["sizePreset"] = id.into();
        }
        for key in ["width", "height"] {
            if dim(&page[key]) && page[key]["value"].as_f64().is_some_and(|n| n > 0.) {
                normalized[key] = page[key].clone();
            }
        }
        let margins = sides(&page["margins"], true);
        if has_fields(&margins) {
            normalized["margins"] = margins;
        }
        if has_fields(&normalized) {
            t["page"] = normalized;
        }
    }
    for key in ["bodyStyle", "palette"] {
        if fields[key].is_string() {
            t[key] = fields[key].take();
        }
    }
    for key in ["header", "footer"] {
        if fields[key].is_object() {
            t[format!("{key}Path")] = paths[key].clone();
        }
        if fields[key].is_object() || fields[key] == false {
            t[key] = fields[key].take();
        }
    }
    if let Some(v) = take(&mut fields, "overflowTemplate") {
        t["overflowTemplate"] = v;
    }
    t
}

fn rules(v: &Value) -> Value {
    let mut out = json!({});
    if v["every"] == "line" || dim(&v["every"]) {
        out["every"] = v["every"].clone();
    }
    if v["color"]["hex"].is_string() {
        out["color"] = v["color"].clone();
    }
    if dim(&v["width"]) {
        out["width"] = v["width"].clone();
    }
    let inset = &v["inset"];
    if dim(inset) {
        out["inset"] = inset.clone();
    } else if inset.is_object() {
        out["inset"] = json!({});
        for key in ["left", "right"] {
            if dim(&inset[key]) {
                out["inset"][key] = inset[key].clone();
            }
        }
    }
    out
}

fn fill(v: &Value) -> bool {
    v["hex"].is_string() || (matches!(v["kind"].as_str(), Some("linear" | "radial")) && v["stops"].is_array())
}

pub(super) fn look(v: &Value) -> Option<Value> {
    let mut out = json!({});
    if fill(&v["background"]) {
        out["background"] = v["background"].clone();
    }
    for key in ["border", "stripe", "icon", "marker", "titleStyle", "body", "label"] {
        let entry = &v[key];
        if entry["color"]["hex"].is_string() {
            out[key]["color"] = entry["color"].clone();
        }
        if matches!(key, "marker" | "label") && entry["rule"]["color"]["hex"].is_string() {
            out[key]["rule"]["color"] = entry["rule"]["color"].clone();
        }
    }
    if fill(&v["label"]["background"]) {
        out["label"]["background"] = v["label"]["background"].clone();
    }
    for key in ["boldColor", "italicColor", "letterSpacing", "wordSpacing", "minWordSpacing", "maxWordSpacing"] {
        let prop = &v["body"][key];
        if matches!(key, "letterSpacing" | "wordSpacing") {
            if length(prop) {
                out["body"][key] = json!({"unit":prop["unit"],"value":prop["value"]});
            }
        } else if if key.ends_with("Color") { prop["hex"].is_string() } else { prop.as_f64().is_some_and(|n| n > 0.) } {
            out["body"][key] = prop.clone();
        }
    }
    has_fields(&out).then_some(out)
}

fn strings(v: &Value, distinct: bool) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    array(v).iter().filter_map(Value::as_str).filter(|s| !distinct || seen.insert(*s)).collect()
}

fn base(e: Named, grid: &Value, capacity: usize) -> (Value, Value) {
    let Named { mut value, path, fields } = e;
    let mut out = Value::Object(serde_json::Map::with_capacity(capacity));
    out["name"] = value["name"].take();
    out["configPath"] = path.into();
    out["fieldPaths"] = fields;
    if value["placement"].is_object() {
        out["placement"] = value["placement"].take();
    }
    if let Some(cell) = cell(&value["grid"], grid) {
        out["grid"] = cell;
    }
    (value, out)
}
pub(super) fn frame(e: Named, grid: &Value) -> Value {
    let (mut f, mut result) = base(e, grid, 24);
    for (field, default) in [("width", "fill"), ("height", "auto")] {
        result[field] =
            size(&f[field]).or_else(|| size(&result["placement"]["size"][field])).unwrap_or_else(|| default.into());
    }
    for (field, default) in [("layer", 1), ("rotate", 0), ("priority", 0)] {
        result[field] = if f[field].is_number() { f[field].take() } else { default.into() };
    }
    for field in ["grow", "shrink"] {
        result[field] = if f[field].as_f64().is_some_and(|n| n >= 0.) { f[field].take() } else { 0.into() };
    }
    result["columns"] = f["columns"].as_f64().unwrap_or(1.).max(1.).round().into();
    for field in ["flow", "pin", "optional", "crossGutter"] {
        result[field] = (f[field] == true).into();
    }
    result["verticalAlign"] = choose(&f["verticalAlign"], &["middle", "bottom", "justify"]).unwrap_or("top").into();
    result["exclude"] = if f["exclude"] == "push" { "push" } else { "none" }.into();
    for (field, allowed) in [
        ("wrap", &["contour"][..]),
        ("overlap", &["allow"]),
        ("direction", &["rtl", "ltr"]),
        ("writingMode", &["horizontal-tb", "vertical-rl"]),
        ("takes", &["h1", "h2", "h3", "h4", "h5", "h6", "toc"]),
    ] {
        if let Some(s) = choose(&f[field], allowed) {
            result[field] = s.into();
        }
    }
    for key in ["minWidth", "maxWidth", "minHeight", "maxHeight", "columnGap"] {
        if dim(&f[key]) {
            result[key] = f[key].take();
        }
    }
    for key in ["style", "next"] {
        if nonempty(&f[key]).is_some() {
            result[key] = f[key].take();
        }
    }
    if f["padding"].is_object() {
        result["padding"] = sides(&f["padding"], false);
    }
    if f["growWith"] == "children" {
        result["growWith"] = "children".into();
    } else {
        let names = strings(&f["growWith"], true).into_iter().filter(|n| !n.trim().is_empty()).collect::<Vec<_>>();
        if !names.is_empty() {
            result["growWith"] = json!(names);
        }
    }
    let fit = &f["fit"];
    result["fit"] = json!({
        "shrinkText":fit["shrinkText"].as_bool().unwrap_or(true),
        "scaleImages":fit["scaleImages"].as_bool().unwrap_or(true),
        "preferContinue":fit["preferContinue"].as_bool().unwrap_or(true),
        "minScale":scale(&fit["minScale"],0.9),
        "imageMinScale":scale(&fit["imageMinScale"],0.8)
    });
    let over = &f["overflow"];
    result["overflow"] = json!({});
    if let Some(v) = nonempty(&over["continueIn"]) {
        result["overflow"]["continueIn"] = v.into();
    }
    if over["mark"].is_string() || over["mark"] == false {
        result["overflow"]["mark"] = over["mark"].clone();
    }
    if let Some(v) = nonempty(&over["fromMark"]).filter(|s| !s.trim().is_empty()) {
        result["overflow"]["fromMark"] = v.into();
    }
    if f["rules"].is_object() {
        result["rules"] = rules(&f["rules"]);
    }
    if let Some(look) = look(&f["look"]) {
        result["look"] = look;
    }
    result
}

pub(super) fn group(e: Named, grid: &Value) -> Value {
    let (g, mut result) = base(e, grid, 10);
    let kind = choose(&g["kind"], &["row", "grid"]).unwrap_or("stack");
    result["kind"] = kind.into();
    result["align"] = choose(&g["align"], &["center", "end", "space-between"]).unwrap_or("start").into();
    result["gap"] = zero(&g["gap"]);
    let modules = g["modules"] == true;
    result["frames"] = if modules { json!([]) } else { json!(strings(&g["frames"], false)) };
    if kind == "grid" || modules && kind == "row" {
        result["rowAlign"] = choose(&g["rowAlign"], &["start", "center", "end"]).unwrap_or("stretch").into();
    }
    if kind == "grid" {
        result["columns"] = g["columns"].as_f64().unwrap_or(1.).floor().max(1.).into();
        for key in ["columnGap", "rowGap"] {
            result[key] = if dim(&g[key]) { g[key].clone() } else { result["gap"].clone() };
        }
        let repeat = &g["repeat"];
        let members = strings(&repeat["frames"], true);
        if !modules && !members.is_empty() {
            result["repeat"] = json!({"frames":members});
            result["frames"] = json!(members);
            if let Some(n) = repeat["max"].as_f64().filter(|n| *n >= 1.) {
                result["repeat"]["max"] = n.floor().into();
            }
        }
    }
    if modules {
        result["modules"] = true.into();
        if let Some(parent) = nonempty(&g["within"]).filter(|p| g["name"] != *p) {
            result["within"] = parent.into();
            if g["templates"].is_array() {
                result["templates"] = json!(strings(&g["templates"], true));
            }
        } else if let Some(dest) = nonempty(&g["overflow"]["continueIn"]) {
            result["overflow"] = json!({"continueIn":dest});
        }
    }
    result
}
