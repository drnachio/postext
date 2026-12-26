//! A diagram written in a fence as the resource that it stands for.
use super::{Value, json};
use crate::Block;

/// A width attribute: a share of the column or a length.
fn width(raw: &str) -> Option<Value> {
    let s = raw.trim();
    let digits = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    // Only a share is written without the zero in front.
    let whole = s.starts_with(|c: char| c.is_ascii_digit()) || digits == s.len();
    let n: f64 = s[..digits].parse().ok().filter(|_| whole)?;
    let share = |n: f64| (n > 0. && n < 1.).then(|| json!(n));
    match s[digits..].trim().to_ascii_lowercase().as_str() {
        "" => share(n),
        "%" => share(n / 100.),
        unit @ ("cm" | "mm" | "in" | "pt" | "px" | "em" | "rem") => Some(json!({"value": n, "unit": unit})),
        _ => None,
    }
}

/// Nodes moved by hand, as `id:x,y` pairs in ems of their labels.
fn nudge(raw: &str) -> Option<Value> {
    let plain = |s: &str| {
        let digits = s.strip_prefix('-').unwrap_or(s);
        let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
        let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        (number(whole) && number(part)).then(|| s.parse::<f64>().ok()).flatten()
    };
    let mut out = json!({});
    for pair in raw.split(|c: char| c.is_whitespace() || c == ';') {
        let Some((id, move_)) = pair.rsplit_once(':').filter(|(id, _)| !id.is_empty()) else { continue };
        if let Some((x, y)) = move_.split_once(',')
            && let (Some(x), Some(y)) = (plain(x), plain(y))
        {
            out[id] = json!({"x": x, "y": y});
        }
    }
    out.as_object().is_some_and(|o| !o.is_empty()).then_some(out)
}

/// With a caption it is numbered and placed as its type is. Without one it
/// stands where it is written, or where `untitled` says.
pub(super) fn fence(block: &Block, model: &Value, config: &Value) -> Value {
    let attr = |k: &str| block.attrs.get(k).map(String::as_str).filter(|s| !s.is_empty());
    let caption = attr("caption").map(str::trim).filter(|s| !s.is_empty());
    let mut placement = json!({});
    if caption.is_none() {
        placement["position"] = config["markdown"]["figurePlacement"].as_str().unwrap_or("here").into();
    }
    if let Some(position) = attr("placement").filter(|p| ["auto", "top", "bottom", "here", "paragraph"].contains(p)) {
        placement["position"] = position.into();
    }
    if attr("size") == Some("page") || attr("span") == Some("page") {
        placement["span"] = "page".into();
    }
    if let Some(width) = attr("width").and_then(width) {
        placement["width"] = width;
    }
    if let Some(align) = attr("align").filter(|a| ["left", "center", "right", "start", "end"].contains(a)) {
        placement["align"] = align.into();
    }
    let mut diagram = json!({"format": model["format"], "source": model["source"]});
    if let Some(theme) = attr("theme") {
        diagram["theme"] = theme.into();
    }
    if let Some(nudge) = attr("nudge").and_then(nudge) {
        diagram["nudge"] = nudge;
    }
    if let Some(reveal) = attr("reveal").filter(|r| matches!(*r, "steps" | "none")) {
        diagram["reveal"] = reveal.into();
    }
    let usual = config["diagrams"]["resourceType"].as_str().filter(|t| !t.is_empty()).unwrap_or("figure");
    let kind = if caption.is_some() { attr("type").unwrap_or(usual) } else { "unnumbered" };
    let mut out = json!({
        "id": model["id"], "kind": "diagram", "typeId": kind, "diagram": diagram,
    });
    if placement.as_object().is_some_and(|p| !p.is_empty()) {
        out["placement"] = placement;
    }
    for (key, value) in [("caption", caption), ("note", attr("note")), ("altText", attr("alt"))] {
        if let Some(value) = value {
            out[key] = value.into();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_widths_and_moves() {
        assert_eq!(width("60%"), Some(json!(0.6)));
        assert_eq!(width("8 CM"), Some(json!({"value": 8., "unit": "cm"})));
        assert_eq!(width(".5"), Some(json!(0.5)));
        assert_eq!([width("120%"), width("2"), width("wide"), width(".5cm"), width("")], [const { None }; 5]);
        assert_eq!(
            nudge("A:1.5,-0.5 b:c:0,2;D:1,x"),
            Some(json!({"A": {"x": 1.5, "y": -0.5}, "b:c": {"x": 0., "y": 2.}}))
        );
        assert_eq!(nudge("A:.5,1"), None);
    }
}
