//! The standalone drawing API. A host that supplies its own font metrics
//! can answer all outstanding label queries at once, without a WASM import
//! or a callback while the paragraph worker is borrowed.
use super::ParagraphSession;
use crate::{Error, Result};
use postext_diagrams::{Book, DrawingItems, Face, Format, Options, Problem, Render, render_with_items};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

fn bad(key: &str) -> Error {
    Error::Configuration(format!("diagram.{key}"))
}

fn string<'a>(obj: &'a Value, key: &str) -> Result<&'a str> {
    obj[key].as_str().ok_or_else(|| bad(key))
}

fn number(obj: &Value, key: &str) -> Result<f64> {
    obj[key].as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad(key))
}

fn book(obj: &Value) -> Result<Book> {
    let dpi = number(obj, "dpi")?;
    let size = number(obj, "bodySizePx")?;
    if dpi <= 0. || size <= 0. {
        return Err(bad("book"));
    }
    Ok(Book {
        dpi,
        size,
        body: string(obj, "bodyFamily")?.into(),
        mono: string(obj, "monoFamily")?.into(),
        text: string(obj, "textHex")?.into(),
        ink: string(obj, "inkHex")?.into(),
        single_ink: obj["singleInk"].as_str().map(Into::into),
    })
}

type FaceKey = (Arc<str>, u64, u16, bool);
type Widths = HashMap<FaceKey, HashMap<String, f64>>;

fn supplied(input: &Value) -> Result<Widths> {
    let mut widths = Widths::new();
    if let Some(labels) = input.get("widths") {
        for label in labels.as_array().ok_or_else(|| bad("widths"))? {
            let face = &label["face"];
            let key = (
                string(face, "family")?.into(),
                number(face, "size")?.to_bits(),
                face["weight"].as_u64().and_then(|n| u16::try_from(n).ok()).ok_or_else(|| bad("weight"))?,
                face["italic"].as_bool().ok_or_else(|| bad("italic"))?,
            );
            let width = number(label, "width")?;
            if width < 0. {
                return Err(bad("widths"));
            }
            widths.entry(key).or_default().insert(string(label, "text")?.into(), width);
        }
    }
    Ok(widths)
}

impl ParagraphSession {
    /// Draw a diagram in the registered faces using the public diagram
    /// settings, without opening a book or laying out a page. An optional
    /// `widths` array supplies host measurements. An incomplete array yields
    /// a `measure` array of missing text and face pairs instead of a drawing.
    pub fn render_diagram(&mut self, input: &Value) -> Result<Value> {
        let source = string(input, "source")?;
        let format = Format::parse(string(input, "format")?).ok_or_else(|| bad("format"))?;
        let settings = &input["diagrams"];
        if !settings.is_object() {
            return Err(bad("diagrams"));
        }
        let book = book(&input["book"])?;
        let nudge = input["nudge"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(id, at)| Ok((id.clone(), (number(at, "x")?, number(at, "y")?))))
            .collect::<Result<_>>()?;
        let external = input.get("widths").is_some();
        let data = RefCell::new((&mut self.composer, supplied(input)?, Vec::new()));
        let body = &self.context.styles.body;
        let measure = |text: &str, face: &Face| {
            let (worker, widths, missing) = &mut *data.borrow_mut();
            let known = widths.entry((face.family.clone(), face.size.to_bits(), face.weight, face.italic)).or_default();
            if let Some(width) = known.get(text) {
                return *width;
            }
            let width = if external {
                missing.push(json!({"text":text,"face":{
                    "family":face.family.as_ref(),"size":face.size,"weight":face.weight,"italic":face.italic
                }}));
                // This pass only discovers labels. A positive estimate
                // keeps chart scales finite until the real widths arrive.
                face.size * 0.5 * text.chars().count() as f64
            } else {
                worker.diagram_label_width(body, text, face)
            };
            known.insert(text.into(), width);
            width
        };
        let options = Options {
            settings,
            themes: &settings["themes"],
            book: &book,
            theme: input["theme"].as_str(),
            width: number(input, "width")?,
            language: input["lang"].as_str().unwrap_or("en"),
            nudge: &nudge,
            measure: &measure,
        };
        let (render, items) = render_with_items(source, format, &options);
        let (_, _, missing) = data.into_inner();
        if !missing.is_empty() {
            return Ok(Value::Object(serde_json::Map::from_iter([("measure".into(), Value::Array(missing))])));
        }
        Ok(exchange(render, items, &book))
    }
}

fn exchange(render: Render, items: DrawingItems, book: &Book) -> Value {
    let mut out = json!({
        "drawing":{"widthPx":render.width,"heightPx":render.height},
        "minStroke":render.min_stroke, "minText":render.min_text,
    });
    let drawing = &mut out["drawing"];
    drawing["items"] = Value::Array(items.items);
    drawing["svg"] = render.svg.into();
    drawing["textFont"] = if render.kind.is_some() { items.family.into() } else { book.body.as_ref().into() };
    out["alt"] = render.alt.into();
    if let Some(kind) = render.kind {
        out["kind"] = kind.name().into();
    } else {
        out["failed"] = true.into();
    }
    if !render.description.is_empty() {
        out["description"] = render.description.into();
    }
    if render.steps > 0 {
        out["steps"] = render.steps.into();
    }
    if !render.nodes.is_empty() {
        out["em"] = render.em.into();
        out["nodes"] = Value::Array(
            render
                .nodes
                .into_iter()
                .map(|n| {
                    let mut item = json!({"id":n.id,"x":n.x,"y":n.y,"w":n.width,"h":n.height,"label":n.label});
                    for (key, value) in [("link", n.link), ("tooltip", n.tooltip), ("target", n.target)] {
                        if let Some(value) = value {
                            item[key] = value.into();
                        }
                    }
                    item
                })
                .collect(),
        );
    }
    out["warnings"] = Value::Array(
        render
            .notices
            .into_iter()
            .map(|n| {
                let name = match n.problem {
                    Problem::SyntaxError => "diagramSyntaxError",
                    Problem::TypeUnsupported => "diagramTypeUnsupported",
                    Problem::StyleIgnored => "diagramStyleIgnored",
                    Problem::UnknownClass => "diagramUnknownClass",
                    Problem::UnknownTheme => "diagramUnknownTheme",
                    Problem::ChartDataMissing => "chartDataMissing",
                    Problem::StaleHint => "diagramStaleHint",
                };
                let mut item = json!({"kind":name});
                if let Some(name) = n.name {
                    item["name"] = name.into();
                }
                if let Some(text) = n.text {
                    item["text"] = text.into();
                }
                if let Some(line) = n.line {
                    item["line"] = line.into();
                }
                item
            })
            .collect(),
    );
    out
}
