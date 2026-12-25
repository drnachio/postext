//! Scores and diagrams as the paths and words of their drawing.
use super::{Record, hex};
use crate::{Color, vdt::Image};
use roxmltree::Node;
use serde_json::{Value, json};

fn number(node: Node<'_, '_>, key: &str) -> Option<f64> {
    node.attribute(key)?.trim().trim_end_matches("px").parse().ok()
}

/// A path is one item for its area and another for its line.
fn path(node: Node<'_, '_>, out: &mut Vec<Value>) {
    let Some(d) = node.attribute("d") else { return };
    let ink = |key| node.attribute(key).filter(|c| *c != "none");
    let opacity = number(node, "opacity");
    let mut put = |mut item: Record| {
        item.set("type", "path").set("d", d).some("opacity", opacity);
        out.push(item.into());
    };
    if let Some(color) = ink("fill") {
        let mut item = Record::default();
        item.set("fill", true).set("color", color);
        put(item);
    }
    if let Some(color) = ink("stroke") {
        let mut item = Record::default();
        item.set("fill", false).set("color", color).set("strokeWidth", number(node, "stroke-width").unwrap_or(1.));
        item.some("lineCap", node.attribute("stroke-linecap")).some("lineJoin", node.attribute("stroke-linejoin"));
        let dash = |s: &str| s.split([' ', ',']).filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>();
        item.some("dash", node.attribute("stroke-dasharray").map(dash));
        put(item);
    }
}

fn words(node: Node<'_, '_>, family: &str, out: &mut Vec<Value>) {
    let mut item = Record::default();
    let weight = number(node, "font-weight").unwrap_or(400.);
    let at = |key| number(node, key).unwrap_or(0.);
    item.set("type", "text").set("x", at("x")).set("y", at("y")).set("text", node.text().unwrap_or_default());
    item.set("sizePx", at("font-size")).set("bold", weight >= 600.).set("weight", weight);
    item.set("italic", node.attribute("font-style") == Some("italic"));
    item.some("color", node.attribute("fill")).some("anchor", node.attribute("text-anchor"));
    let own = node.attribute("font-family").map(|f| f.replace('\'', ""));
    item.some("family", own.filter(|f| f != family));
    out.push(item.into());
}

/// A diagram at the size of its own drawing. The page scales it to its place.
pub(super) fn diagram(image: &Image, family: &str, ink: Color) -> Option<Value> {
    let info = image.diagram.as_deref()?;
    let mut out = Record::default();
    out.set("color", hex(ink)).set("systems", json!([]));
    if info.width > 0. {
        let svg = image.svg.as_deref()?;
        let scale = image.bounds.width / info.width;
        let height = image.bounds.height / scale;
        let mut items = vec![];
        let tree = roxmltree::Document::parse(svg).ok()?;
        for node in tree.descendants() {
            match node.tag_name().name() {
                "path" => path(node, &mut items),
                "text" => words(node, family, &mut items),
                _ => (),
            }
        }
        let system = json!({"widthPx":info.width,"heightPx":height,"items":items,"svg":svg,"textFont":family});
        out.set("systems", json!([{"y":0,"width":info.width,"height":height,"system":system}]));
        out.set("alt", image.alt.as_ref());
        let nodes = info.nodes.iter().map(|n| {
            let mut out = Record::default();
            out.set("id", n.id.as_ref()).set("label", n.label.as_ref());
            out.set("x", n.area.x * info.width).set("y", n.area.y * height);
            out.set("w", n.area.width * info.width).set("h", n.area.height * height);
            out.some("link", n.link.as_deref()).some("tooltip", n.tooltip.as_deref());
            out.some("target", n.target.as_deref());
            Value::from(out)
        });
        let nodes: Vec<_> = nodes.collect();
        let mut about = Record::default();
        about.some("type", info.kind).set("scale", scale).set("em", info.em).set("nodes", nodes);
        about.set("minStrokePx", info.min_stroke * scale).set("minTextPx", info.min_text * scale);
        about.set("description", info.description.as_ref()).set("warnings", json!([]));
        if info.steps > 0 {
            about.set("steps", info.steps);
        }
        out.flag("reveal", info.reveal).set("diagram", about);
    }
    Some(out.into())
}
