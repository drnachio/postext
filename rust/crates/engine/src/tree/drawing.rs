//! Scores and diagrams as the paths and words of their drawing.
use super::{Record, Sheet, font, hex, rect};
use crate::tree::value::{Value, json};
use crate::{
    engraving::ScoreStyle,
    vdt::{Fragment, Image, Location, Object},
};
use roxmltree::Node;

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

/// The words of a diagram have a weight, those of a score are plain or bold.
fn words(node: Node<'_, '_>, family: &str, diagram: bool, out: &mut Vec<Value>) {
    let mut item = Record::default();
    let named = if node.attribute("font-weight") == Some("bold") { 700. } else { 400. };
    let weight = number(node, "font-weight").unwrap_or(named);
    let at = |key| number(node, key).unwrap_or(0.);
    item.set("type", "text").set("x", at("x")).set("y", at("y")).set("text", node.text().unwrap_or_default());
    item.set("sizePx", at("font-size")).set("bold", weight >= 600.);
    item.some("weight", diagram.then_some(weight));
    item.set("italic", node.attribute("font-style") == Some("italic"));
    item.some("color", node.attribute("fill")).some("anchor", node.attribute("text-anchor"));
    let own = node.attribute("font-family").map(|f| f.replace('\'', ""));
    item.some("family", own.filter(|f| f != family));
    out.push(item.into());
}

/// One system of a score in the text, as a line of its own height. The system
/// keeps the size of its drawing, and a narrower room reduces it. It returns
/// the number of the system in the score.
pub(super) fn score(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, place: Location) -> usize {
    let Sheet { book, .. } = sheet;
    let Some((Object::Vector { bounds, alt, .. }, block)) = f.object.as_deref().zip(book.block(f.block)) else {
        return 0;
    };
    let styles = sheet.styles(f);
    let style = ScoreStyle::of(styles, block.attrs.get("style").map(String::as_str));
    let (family, page) = (style.family(), &styles.page);
    let first = page.frames(0, false).first().map(|r| page.page_to_flow(page.trim()).bounds(*r).width);
    let column = first.unwrap_or(bounds.width);
    let parts = book.locations(f.block);
    let index = parts.iter().position(|l| *l == place).unwrap_or_default();
    let engraving = block.model.as_deref().and_then(|m| style.engraving(book.document(), m, column));
    let drawn = engraving.and_then(|e| e.systems.get(index));
    let system = drawn.map_or_else(
        || json!({"widthPx":column,"heightPx":bounds.height * column / bounds.width,"items":[],"svg":"","textFont":family}),
        |s| json!({"widthPx":s.width,"heightPx":s.height,"items":notes(&s.svg, family),"svg":&*s.svg,"textFont":family}),
    );
    let area = sheet.place(f.transform.bounds(*bounds));
    let segment = json!({"kind":"score","text":"\u{fffc}","width":area.width,"scoreSystem":system});
    let mut line = json!({"text":"","bbox":rect(area),"baseline":area.bottom(),"hyphenated":false,
        "segments":[segment],"isLastLine":true,"plainStart":0,"plainEnd":1});
    if let Some(span) = book.source(f.block) {
        // The systems after the first one stand at the end of the source.
        let start = if index == 0 { span.start.utf16 } else { span.end.utf16 };
        out.set("sourceStart", start).set("sourceEnd", span.end.utf16);
        line["sourceStart"] = start.into();
        line["sourceEnd"] = span.end.utf16.into();
    }
    let mut info = Record::default();
    info.set("index", index).set("count", parts.len());
    let alt = if alt.is_empty() { block.model.as_deref().map(told).unwrap_or_default() } else { alt.to_string() };
    info.some("alt", Some(alt).filter(|a| index == 0 && !a.is_empty()));
    out.set("fontString", font(sheet.book, family, 400, false, styles.body.text.size)).set("color", hex(style.ink()));
    out.set("lines", json!([line])).set("score", info).set("sourceMap", json!([])).set("plainPrefixLen", 0);
    index
}

/// The title and the composer that a score in ABC tells by itself.
fn told(score: &serde_json::Value) -> String {
    let source = score["source"].as_str().filter(|_| score["format"] == "abc").unwrap_or_default();
    let field = |key: &str| source.lines().find_map(|l| l.strip_prefix(key).map(str::trim).filter(|s| !s.is_empty()));
    [field("T:"), field("C:")].into_iter().flatten().collect::<Vec<&str>>().join(", ")
}

/// The systems of a score that is a figure, one under another.
pub(super) fn music(sheet: Sheet<'_>, f: &Fragment, image: &Image, spec: &serde_json::Value) -> Record {
    let Sheet { book, .. } = sheet;
    let (score, width) = (&spec["score"], image.bounds.width);
    let style = ScoreStyle::of(sheet.styles(f), score["styleId"].as_str());
    let engraving = style.engraving(book.document(), score, width);
    let family = style.family();
    let mut y = 0.;
    let systems = engraving.iter().flat_map(|e| e.systems.iter()).map(|s| {
        let system = json!({"widthPx":s.width,"heightPx":s.height,"items":notes(&s.svg, family),"svg":&*s.svg,"textFont":family});
        let out = json!({"system":system,"y":y,"width":s.width,"height":s.height});
        y += s.height + style.gap();
        out
    });
    let mut out = Record::default();
    out.set("systems", systems.collect::<Vec<_>>()).set("color", hex(style.ink()));
    let alt = spec["altText"].as_str().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let alt = alt.unwrap_or_else(|| engraving.map_or_else(|| told(score), |e| e.name()));
    out.some("alt", Some(alt).filter(|s| !s.is_empty()));
    out
}

/// The paths and the words of an engraved system. What takes the ink of the
/// score has no colour of its own.
fn notes(svg: &str, family: &str) -> Vec<Value> {
    let mut items = vec![];
    let Ok(tree) = roxmltree::Document::parse(svg) else { return items };
    for node in tree.descendants() {
        match node.tag_name().name() {
            "path" => path(node, &mut items),
            "text" => words(node, family, false, &mut items),
            _ => (),
        }
    }
    for item in items.iter_mut().filter_map(Value::as_object_mut) {
        if item.get("color").is_some_and(|c| c == "currentColor") {
            item.shift_remove("color");
        }
    }
    items
}

/// A diagram at the size of its own drawing. The page scales it to its place.
pub(crate) fn diagram(image: &Image, styles: &crate::Styles) -> Option<Value> {
    let body = &styles.body.text;
    let family = styles.settings["diagrams"]["font"]["family"].as_str().unwrap_or(&body.family);
    let ink = body.color;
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
                "text" => words(node, family, true, &mut items),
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
        about.some("type", info.kind).set("scale", scale);
        // Only a graph has nodes to tell.
        if info.em > 0. {
            about.set("em", info.em).set("nodes", nodes);
        }
        about.set("minStrokePx", info.min_stroke * scale).set("minTextPx", info.min_text * scale);
        if !info.description.is_empty() {
            about.set("description", info.description.as_ref());
        }
        about.set("warnings", json!([]));
        if info.steps > 0 {
            about.set("steps", info.steps);
        }
        about.flag("reveal", info.reveal);
        out.set("diagram", about);
    } else {
        out.set("diagram", json!({"scale":1,"failed":true,"warnings":[],"minStrokePx":0,"minTextPx":0}));
    }
    Some(out.into())
}
